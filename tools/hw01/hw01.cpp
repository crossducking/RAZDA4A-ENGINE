// Off-screen D3D12 probe. Synthetic 16-byte BC7 blocks, no game or capture.
#include "host.h"
#include <d3d12.h>
#include <d3dcompiler.h>
#include <dxgi1_6.h>
#include <wrl/client.h>
#include <intrin.h>
#include <atomic>
#include <thread>
using Microsoft::WRL::ComPtr;
extern "C" {
void* make_layout(unsigned n, unsigned* axes);
void linearize(void*,size_t,const void*,void*);
void free_layout(void*);
void unpack(const void*,size_t,void*,size_t);
}
using Buf=ComPtr<ID3D12Resource>;
using List=ID3D12GraphicsCommandList;
ComPtr<ID3D12Device> dev;
void check(HRESULT h,int line){
    if(FAILED(h)){fprintf(stderr,"HRESULT %08x at line %d\n",unsigned(h),line);throw runtime_error("D3D12 failure");}
}
#define HR(expr) check((expr),__LINE__)
Buf alloc(D3D12_RESOURCE_DESC d,D3D12_HEAP_TYPE kind,D3D12_RESOURCE_STATES init){
    D3D12_HEAP_PROPERTIES p{};p.Type=kind;p.CreationNodeMask=p.VisibleNodeMask=1;
    Buf b;
    HR(dev->CreateCommittedResource(&p,D3D12_HEAP_FLAG_NONE,&d,init,nullptr,IID_PPV_ARGS(&b)));
    return b;
}
Buf buffer(unsigned bytes,D3D12_HEAP_TYPE kind=D3D12_HEAP_TYPE_DEFAULT,bool uav=false){
    D3D12_RESOURCE_DESC d{};d.Dimension=D3D12_RESOURCE_DIMENSION_BUFFER;
    d.Width=bytes;d.Height=1;d.DepthOrArraySize=1;d.MipLevels=1;d.SampleDesc.Count=1;
    d.Layout=D3D12_TEXTURE_LAYOUT_ROW_MAJOR;
    if(uav)d.Flags=D3D12_RESOURCE_FLAG_ALLOW_UNORDERED_ACCESS;
    return alloc(d,kind,kind==D3D12_HEAP_TYPE_UPLOAD?D3D12_RESOURCE_STATE_GENERIC_READ:
           kind==D3D12_HEAP_TYPE_READBACK?D3D12_RESOURCE_STATE_COPY_DEST:D3D12_RESOURCE_STATE_COMMON);
}
Buf texture(unsigned x,unsigned y,bool rt=false){
    D3D12_RESOURCE_DESC d{};d.Dimension=D3D12_RESOURCE_DIMENSION_TEXTURE2D;
    d.Width=x;d.Height=y;d.DepthOrArraySize=1;d.MipLevels=1;d.SampleDesc.Count=1;
    d.Format=rt?DXGI_FORMAT_R8G8B8A8_UNORM:DXGI_FORMAT_BC7_UNORM;
    if(rt)d.Flags=D3D12_RESOURCE_FLAG_ALLOW_RENDER_TARGET;
    return alloc(d,D3D12_HEAP_TYPE_DEFAULT,rt?D3D12_RESOURCE_STATE_RENDER_TARGET:D3D12_RESOURCE_STATE_COPY_DEST);
}
void* mapBuf(ID3D12Resource* b,size_t read=0){
    D3D12_RANGE range{0,read};void* p;HR(b->Map(0,&range,&p));return p;
}
void barrier(List* l,ID3D12Resource* b,D3D12_RESOURCE_STATES from,D3D12_RESOURCE_STATES to){
    D3D12_RESOURCE_BARRIER r{};r.Transition={b,0,from,to};l->ResourceBarrier(1,&r);
}
struct Lane{
    ComPtr<ID3D12CommandQueue> q;
    ComPtr<ID3D12CommandAllocator> a;
    ComPtr<List> l;
    ComPtr<ID3D12Fence> f;
    ComPtr<ID3D12QueryHeap> times;
    HANDLE wake=CreateEvent(nullptr,FALSE,FALSE,nullptr);
    UINT64 id=0,freq=0;
    Buf stamps;
    Lane(D3D12_COMMAND_LIST_TYPE type, bool timeCopy=false){
        D3D12_COMMAND_QUEUE_DESC d{};d.Type=type;
        HR(dev->CreateCommandQueue(&d,IID_PPV_ARGS(&q)));
        HR(dev->CreateCommandAllocator(type,IID_PPV_ARGS(&a)));
        HR(dev->CreateCommandList(0,type,a.Get(),nullptr,IID_PPV_ARGS(&l)));HR(l->Close());
        HR(dev->CreateFence(0,D3D12_FENCE_FLAG_NONE,IID_PPV_ARGS(&f)));
        if(type!=D3D12_COMMAND_LIST_TYPE_COPY||timeCopy){
            HR(q->GetTimestampFrequency(&freq));
            D3D12_QUERY_HEAP_DESC h{type==D3D12_COMMAND_LIST_TYPE_COPY
                ?D3D12_QUERY_HEAP_TYPE_COPY_QUEUE_TIMESTAMP:D3D12_QUERY_HEAP_TYPE_TIMESTAMP,2,0};
            HR(dev->CreateQueryHeap(&h,IID_PPV_ARGS(&times)));
            stamps=buffer(16,D3D12_HEAP_TYPE_READBACK);
        }
    }
    ~Lane(){CloseHandle(wake);}
    void stamp(int i){l->EndQuery(times.Get(),D3D12_QUERY_TYPE_TIMESTAMP,i);}
    List* begin(){HR(a->Reset());HR(l->Reset(a.Get(),nullptr));if(times)stamp(0);return l.Get();}
    void end(){
        if(times){stamp(1);l->ResolveQueryData(times.Get(),D3D12_QUERY_TYPE_TIMESTAMP,0,2,stamps.Get(),0);}
        HR(l->Close());
    }
    void send(){
        ID3D12CommandList* lists[]={l.Get()};q->ExecuteCommandLists(1,lists);HR(q->Signal(f.Get(),++id));
    }
    void wait(){
        if(f->GetCompletedValue()<id){
            HR(f->SetEventOnCompletion(id,wake));
            require(WaitForSingleObject(wake,10000)==WAIT_OBJECT_0,"GPU timeout");
        }
        HR(dev->GetDeviceRemovedReason());
    }
    void run(){send();wait();}
    double gpu(){
        auto p=(UINT64*)mapBuf(stamps.Get(),16);auto dt=p[1]-p[0];stamps->Unmap(0,nullptr);
        return dt*1e6/freq;
    }
};
ComPtr<ID3DBlob> shader(const char* source,const char* profile){
    ComPtr<ID3DBlob> code,diag;
    auto h=D3DCompile(source,strlen(source),nullptr,nullptr,nullptr,"main",profile,
                      D3DCOMPILE_OPTIMIZATION_LEVEL3,0,&code,&diag);
    if(FAILED(h)&&diag)fprintf(stderr,"%s",(char*)diag->GetBufferPointer());
    HR(h);return code;
}
ComPtr<ID3D12RootSignature> signature(D3D12_ROOT_PARAMETER* arg,UINT n){
    D3D12_ROOT_SIGNATURE_DESC d{n,arg,0,nullptr,D3D12_ROOT_SIGNATURE_FLAG_NONE};
    ComPtr<ID3DBlob> bin;HR(D3D12SerializeRootSignature(&d,D3D_ROOT_SIGNATURE_VERSION_1,&bin,nullptr));
    ComPtr<ID3D12RootSignature> rs;
    HR(dev->CreateRootSignature(0,bin->GetBufferPointer(),bin->GetBufferSize(),IID_PPV_ARGS(&rs)));
    return rs;
}
struct Convert {
    ComPtr<ID3D12RootSignature> rs;
    ComPtr<ID3D12PipelineState> pso;
    Convert(bool chase=false){
        D3D12_ROOT_PARAMETER a[4]{};
        a[0].ParameterType=a[1].ParameterType=D3D12_ROOT_PARAMETER_TYPE_SRV;
        a[1].Descriptor.ShaderRegister=1;
        a[2].ParameterType=D3D12_ROOT_PARAMETER_TYPE_UAV;
        a[3].ParameterType=D3D12_ROOT_PARAMETER_TYPE_32BIT_CONSTANTS;a[3].Constants.Num32BitValues=1;
        rs=signature(a,4);
        auto cs=shader(chase?R"(
          ByteAddressBuffer inputData:register(t0);
          RWByteAddressBuffer result:register(u0);
          cbuffer C:register(b0){uint start;};
          [numthreads(1,1,1)] void main(){
            uint x=start;
            [loop] for(uint i=0;i<4096;i++)x=inputData.Load(x*4);
            result.Store(0,x);
          })":R"(
          ByteAddressBuffer inputData:register(t0);
          ByteAddressBuffer axis:register(t1);
          RWByteAddressBuffer result:register(u0);
          cbuffer C:register(b0){uint width;};
          [numthreads(16,16,1)] void main(uint3 tid:SV_DispatchThreadID){
            uint src=axis.Load(4*tid.x)+axis.Load(4*(width+tid.y));
            result.Store4(16*(tid.x+tid.y*width),inputData.Load4(16*src));
          })","cs_5_0");
        D3D12_COMPUTE_PIPELINE_STATE_DESC d{};d.pRootSignature=rs.Get();
        d.CS={cs->GetBufferPointer(),cs->GetBufferSize()};HR(dev->CreateComputePipelineState(&d,IID_PPV_ARGS(&pso)));
    }
    void record(List* l,ID3D12Resource* src,ID3D12Resource* axis,ID3D12Resource* out,UINT n){
        l->SetComputeRootSignature(rs.Get());l->SetPipelineState(pso.Get());
        l->SetComputeRootShaderResourceView(0,src->GetGPUVirtualAddress());
        l->SetComputeRootShaderResourceView(1,axis->GetGPUVirtualAddress());
        l->SetComputeRootUnorderedAccessView(2,out->GetGPUVirtualAddress());
        l->SetComputeRoot32BitConstant(3,n,0);l->Dispatch(n/16,n/16,1);
    }
};
// Latency of one *dependent* load. Rotate over the 64 MiB ring so a repeated
// small chain cannot stay in GPU caches. No CPU wait inside the timed region.
void dependent(Lane& g){
    Convert probe(true);
    constexpr unsigned bytes=64*MiB;
    auto up=buffer(bytes,D3D12_HEAP_TYPE_UPLOAD),local=buffer(bytes),out=buffer(256,D3D12_HEAP_TYPE_DEFAULT,true);
    auto rd=buffer(256,D3D12_HEAP_TYPE_READBACK);
    vector<unsigned> order(bytes/64);iota(order.begin(),order.end(),0);
    mt19937 rng(322);shuffle(order.begin(),order.end(),rng);
    vector<unsigned> ring(bytes/4);
    for(size_t i=0;i<order.size();++i)ring[order[i]*16]=order[(i+1)%order.size()]*16;
    memcpy(mapBuf(up.Get()),ring.data(),bytes);up->Unmap(0,nullptr);
    g.begin()->CopyBufferRegion(local.Get(),0,up.Get(),0,bytes);g.end();g.run();
    for(int mode:{0,1}){
        auto src=((mode!=0)!=rev)?up.Get():local.Get();
        vector<double> v;
        for(unsigned j=0;j<45;j++){
            unsigned base=j*4096;
            auto l=g.begin();
            barrier(l,out.Get(),D3D12_RESOURCE_STATE_COMMON,D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
            l->SetComputeRootSignature(probe.rs.Get());l->SetPipelineState(probe.pso.Get());
            l->SetComputeRootShaderResourceView(0,src->GetGPUVirtualAddress());
            l->SetComputeRootShaderResourceView(1,src->GetGPUVirtualAddress());
            l->SetComputeRootUnorderedAccessView(2,out->GetGPUVirtualAddress());
            l->SetComputeRoot32BitConstant(3,order[base]*16,0);l->Dispatch(1,1,1);
            barrier(l,out.Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,D3D12_RESOURCE_STATE_COPY_SOURCE);
            l->CopyBufferRegion(rd.Get(),0,out.Get(),0,4);g.end();g.run();
            if(j>=4)v.push_back(g.gpu()/4096);
            unsigned got=*(unsigned*)mapBuf(rd.Get(),4);rd->Unmap(0,nullptr);
            require(got==order[base+4096]*16,"GPU pointer chain mismatch");
        }
        report(src==up.Get()?"gpu_load_ram":"gpu_load_vram",bytes,v);
    }
}
void transfer(Lane& copy,Lane& gfx){
    const unsigned cap=64*MiB;
    auto up=buffer(cap,D3D12_HEAP_TYPE_UPLOAD),a=buffer(cap),b=buffer(cap),rd=buffer(cap,D3D12_HEAP_TYPE_READBACK);
    vector<unsigned> random(cap/4);mt19937 rng(42);for(auto& x:random)x=rng();
    auto p=mapBuf(up.Get());memcpy(p,random.data(),cap);
    auto l=copy.begin();l->CopyBufferRegion(a.Get(),0,up.Get(),0,cap);copy.end();copy.run();
    vector<unsigned> sizes={4096u,65536u,256*1024u,MiB,4*MiB,16*MiB,64*MiB};
    if(rev)reverse(sizes.begin(),sizes.end());
    copy.begin();copy.end();measure("empty_fence",0,101,[&]{copy.run();});
    // Identical 4 MiB, three granularities of CPU synchronization.
    for(int mode:{0,1,2}){
        vector<double> v;
        for(int j=-5;j<41;j++){
            double t=now();
            const int lists=mode==0?64:1,regions=mode==1?64:1;
            UINT chunk=mode==2?4*MiB:65536;
            for(int i=0;i<lists;i++){
                auto cmd=copy.begin();
                for(int k=0;k<regions;k++){
                    unsigned offset=(i+k)*chunk;
                    cmd->CopyBufferRegion(a.Get(),offset,up.Get(),offset,chunk);
                }
                copy.end();copy.run();
            }
            auto dt=now()-t;if(j>=0)v.push_back(dt);
        }
        report(mode==0?"64_waits":mode==1?"64_regions":"1_region",4*MiB,v);
    }
    for(auto n:sizes){
        int count=n>=16*MiB?31:61;
        measure("write_upload",n,count,[&]{memcpy(p,random.data(),n);_mm_sfence();});
        auto sample=[&](string name,ID3D12Resource* dst,ID3D12Resource* src){
            copy.begin()->CopyBufferRegion(dst,0,src,0,n);copy.end();
            measure(name+"_wall",n,count,[&]{copy.run();});
            auto cmd=gfx.begin();
            const unsigned batch=min(64u,max(1u,(4*MiB)/n));
            for(unsigned i=0;i<batch;i++)cmd->CopyBufferRegion(dst,i*n,src,i*n,n);
            gfx.end();vector<double> v;
            for(int i=-4;i<count;i++){gfx.run();if(i>=0)v.push_back(gfx.gpu()/batch);}
            report(name+"_batch_gpu",n,v);
        };
        sample("h2d",a.Get(),up.Get());sample("local",b.Get(),a.Get());sample("d2h",rd.Get(),b.Get());
        auto read=mapBuf(rd.Get(),n);require(!memcmp(read,random.data(),n),"copy mismatch");rd->Unmap(0,nullptr);
    }
    up->Unmap(0,nullptr);
}
struct Draw {
    ComPtr<ID3D12RootSignature> rs;
    ComPtr<ID3D12PipelineState> pso;
    ComPtr<ID3D12DescriptorHeap> heap;
    Buf target=texture(1920,1080,true);
    Draw(){
        rs=signature(nullptr,0);
        auto vs=shader("float4 main(uint i:SV_VertexID):SV_Position{return float4(i==2?3:-1,i==1?3:-1,0,1);}","vs_5_0");
        auto ps=shader(R"(
          float4 main(float4 pos:SV_Position):SV_Target {
            float4 a=pos.xyxy*0.00051+float4(.1,.2,.3,.4);
            [unroll] for(int i=0;i<64;i++) a=frac(a.yzwx*1.72+a.wxyz*a+0.033);
            return a;
          })","ps_5_0");
        D3D12_GRAPHICS_PIPELINE_STATE_DESC d{};d.pRootSignature=rs.Get();
        d.VS={vs->GetBufferPointer(),vs->GetBufferSize()};d.PS={ps->GetBufferPointer(),ps->GetBufferSize()};
        d.SampleMask=UINT_MAX;d.SampleDesc.Count=1;d.NumRenderTargets=1;d.RTVFormats[0]=DXGI_FORMAT_R8G8B8A8_UNORM;
        d.RasterizerState.FillMode=D3D12_FILL_MODE_SOLID;d.RasterizerState.CullMode=D3D12_CULL_MODE_NONE;
        d.RasterizerState.DepthClipEnable=TRUE;
        d.BlendState.RenderTarget[0].RenderTargetWriteMask=D3D12_COLOR_WRITE_ENABLE_ALL;
        d.PrimitiveTopologyType=D3D12_PRIMITIVE_TOPOLOGY_TYPE_TRIANGLE;
        HR(dev->CreateGraphicsPipelineState(&d,IID_PPV_ARGS(&pso)));
        D3D12_DESCRIPTOR_HEAP_DESC h{D3D12_DESCRIPTOR_HEAP_TYPE_RTV,1};
        HR(dev->CreateDescriptorHeap(&h,IID_PPV_ARGS(&heap)));
        dev->CreateRenderTargetView(target.Get(),nullptr,heap->GetCPUDescriptorHandleForHeapStart());
    }
    void record(List* l){
        auto handle=heap->GetCPUDescriptorHandleForHeapStart();
        D3D12_VIEWPORT vp{0,0,1920,1080,0,1};D3D12_RECT sc{0,0,1920,1080};
        l->SetGraphicsRootSignature(rs.Get());l->SetPipelineState(pso.Get());
        l->RSSetViewports(1,&vp);l->RSSetScissorRects(1,&sc);l->OMSetRenderTargets(1,&handle,FALSE,nullptr);
        l->IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        for(unsigned i=0;i<4;i++)l->DrawInstanced(3,1,0,0);
    }
};
void pressure(Lane& g,Lane& c,Convert& cv,Draw& draw,Buf& in,Buf& axis,Buf& out,unsigned n,string prefix){
    draw.record(g.begin());g.end();
    const unsigned bytes=n*n*16;
    for(int batch:{1,8}){
        auto l=c.begin();
        barrier(l,out.Get(),D3D12_RESOURCE_STATE_COMMON,D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
        for(int k=0;k<batch;k++){
            if(k){D3D12_RESOURCE_BARRIER b{};b.Type=D3D12_RESOURCE_BARRIER_TYPE_UAV;b.UAV.pResource=out.Get();l->ResourceBarrier(1,&b);}
            cv.record(l,in.Get(),axis.Get(),out.Get(),n);
        }
        barrier(l,out.Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,D3D12_RESOURCE_STATE_COMMON);
        c.end();
        vector<double> gr[2],wall[2],cs;
        // Interleave control and treatment, balance which queue is issued first.
        for(int j=-16;j<82;j++){
            int both=((j+16)%4==1||(j+16)%4==2)^rev;
            const bool first=((j+16)/4)%2;
            double t=now();
            if(both&&first)c.send();
            g.send();
            if(both&&!first)c.send();
            g.wait();if(both)c.wait();
            double end=now();
            if(j>=0){wall[both].push_back(end-t);gr[both].push_back(g.gpu());if(both)cs.push_back(c.gpu());}
        }
        report(prefix+"draw_alone_gpu",batch*bytes,gr[0]);report(prefix+"draw_paired_gpu",batch*bytes,gr[1]);
        report(prefix+"draw_alone_wall",batch*bytes,wall[0]);report(prefix+"draw_paired_wall",batch*bytes,wall[1]);
        report(prefix+"paired_compute_gpu",batch*bytes,cs);
    }
}
void paths(Lane& g,Lane& c,Convert& cv,Draw& draw,unsigned n,bool quick){
    const unsigned bytes=n*n*16;
    vector<unsigned> axes(2*n),src(bytes/4),ref(bytes/4);
    auto layout=make_layout(n,axes.data());
    auto axis=buffer(n*8,D3D12_HEAP_TYPE_UPLOAD),up=buffer(bytes,D3D12_HEAP_TYPE_UPLOAD);
    auto input=buffer(bytes),out=buffer(bytes,D3D12_HEAP_TYPE_DEFAULT,true);
    auto tex=texture(n*4,n*4),rd=buffer(bytes,D3D12_HEAP_TYPE_READBACK);
    memcpy(mapBuf(axis.Get()),axes.data(),n*8);axis->Unmap(0,nullptr);
    auto dst=mapBuf(up.Get());
    D3D12_TEXTURE_COPY_LOCATION loc{};loc.pResource=tex.Get();loc.Type=D3D12_TEXTURE_COPY_TYPE_SUBRESOURCE_INDEX;
    D3D12_TEXTURE_COPY_LOCATION row{};row.Type=D3D12_TEXTURE_COPY_TYPE_PLACED_FOOTPRINT;
    row.PlacedFootprint.Footprint={DXGI_FORMAT_BC7_UNORM,n*4,n*4,1,n*16};
    mt19937 rng(101+n);for(auto& v:src)v=rng();
    const auto original=src;
    vector<unsigned char> archive;
    if(!quick&&n>=512){
        FILE* f=fopen((to_string(bytes)+".z").c_str(),"rb");require(f!=nullptr,"zlib input");
        fseek(f,0,SEEK_END);archive.resize(ftell(f));rewind(f);
        require(fread(archive.data(),1,archive.size(),f)==archive.size(),"fixture read");fclose(f);
        printf("zlib input %zu output %u\n",archive.size(),bytes);
    }
    measure("cpu_detile_ram",bytes,41,[&]{linearize(layout,n,src.data(),ref.data());});
    vector<int> paths={0,1,2};if(rev)reverse(paths.begin(),paths.end());
    auto setReady=[&](List* l){barrier(l,tex.Get(),D3D12_RESOURCE_STATE_COPY_DEST,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);};
    setReady(g.begin());g.end();g.run();
    for(int mode:paths){
        src=original;
        const string label=mode==0?"cpu":mode==1?"staged":"direct";
        // Distinct verification input per path. All methods use the same seeded
        // payload for timing. Only the first warmup uses this modified input.
        src[0]^=unsigned(0xfedc0001+mode);
        linearize(layout,n,src.data(),ref.data());
        auto record=[&]{
            auto l=g.begin();
            barrier(l,tex.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_COPY_DEST);
            if(mode){
                if(mode==1){
                    l->CopyBufferRegion(input.Get(),0,up.Get(),0,bytes);
                    barrier(l,input.Get(),D3D12_RESOURCE_STATE_COPY_DEST,D3D12_RESOURCE_STATE_NON_PIXEL_SHADER_RESOURCE);
                }
                barrier(l,out.Get(),D3D12_RESOURCE_STATE_COMMON,D3D12_RESOURCE_STATE_UNORDERED_ACCESS);
                cv.record(l,mode==1?input.Get():up.Get(),axis.Get(),out.Get(),n);
                barrier(l,out.Get(),D3D12_RESOURCE_STATE_UNORDERED_ACCESS,D3D12_RESOURCE_STATE_COPY_SOURCE);
            }
            row.pResource=mode?out.Get():up.Get();
            l->CopyTextureRegion(&loc,0,0,0,&row,nullptr);
            setReady(l);g.end();
        };
        auto fill=[&]{
            if(mode)memcpy(dst,src.data(),bytes);
            else linearize(layout,n,src.data(),dst);
            _mm_sfence();
        };
        auto verify=[&]{
            auto l=g.begin();
            barrier(l,tex.Get(),D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE,D3D12_RESOURCE_STATE_COPY_SOURCE);
            row.pResource=rd.Get();l->CopyTextureRegion(&row,0,0,0,&loc,nullptr);
            barrier(l,tex.Get(),D3D12_RESOURCE_STATE_COPY_SOURCE,D3D12_RESOURCE_STATE_PIXEL_SHADER_RESOURCE);
            g.end();g.run();
            auto data=mapBuf(rd.Get(),bytes);require(!memcmp(data,ref.data(),bytes),"BC7 bytes differ");rd->Unmap(0,nullptr);
        };
        fill();record();g.run();verify();
        src[0]^=unsigned(0xfedc0001+mode);
        linearize(layout,n,src.data(),ref.data());
        vector<double> prep,wall,gpu;
        for(int i=-7;i<41;i++){
            double t=now();fill();record();double ready=now();g.run();double end=now();
            if(i>=0){prep.push_back(ready-t);wall.push_back(end-t);gpu.push_back(g.gpu());}
        }
        verify();
        report(label+"_e2e",bytes,wall);report(label+"_prepare",bytes,prep);report(label+"_gpu",bytes,gpu);
        if(!archive.empty()){
            auto decode=[&]{unpack(archive.data(),archive.size(),src.data(),bytes);};
            if(mode==0)measure("inflate_only",bytes,31,decode);
            decode();linearize(layout,n,src.data(),ref.data());
            measure(label+"_zlib_e2e",bytes,31,[&]{decode();fill();record();g.run();});
            verify();
        }
    }
    if(!quick&&n==1024){
        memcpy(dst,src.data(),bytes);_mm_sfence();
        g.begin()->CopyBufferRegion(input.Get(),0,up.Get(),0,bytes);g.end();g.run();
        pressure(g,c,cv,draw,input,axis,out,n,"vram_");
        pressure(g,c,cv,draw,up,axis,out,n,"pcie_");
    }
    up->Unmap(0,nullptr);free_layout(layout);
    printf("BC7 %u bytes: all 3 routes exact\n",bytes);fflush(stdout);
}
// Contend for cores and cache with other copies of the same decode-independent
// conversion. No CPU affinity, no priority changes and no work on the game.
void contention(){
    constexpr unsigned n=512, size=n*n*16;
    vector<unsigned> axes(n*2);
    auto layout=make_layout(n,axes.data());
    vector<int> counts={0,1,2,4,6,10};
    if(rev)reverse(counts.begin(),counts.end());
    vector<unsigned> src(size/4),dst(size/4);
    mt19937 rng(825);for(auto& x:src)x=rng();
    for(int workers:counts){
        atomic<bool> stop{false};atomic<int> ready{0};vector<thread> threads;
        for(int k=0;k<workers;k++)threads.emplace_back([&]{
            vector<unsigned> from(src),to(size/4);
            linearize(layout,n,from.data(),to.data());++ready;
            while(!stop.load(memory_order_relaxed))linearize(layout,n,from.data(),to.data());
        });
        while(ready.load()!=workers)Sleep(1);
        Sleep(8);
        measure("foreground_bg"+to_string(workers),size,101,[&]{linearize(layout,n,src.data(),dst.data());});
        stop=true;for(auto& t:threads)t.join();
    }
    free_layout(layout);
}
#include "memory.h"
int main(int argc,char** argv){
    try {
        rev=argc>1&&string(argv[1])=="reverse";
        bool quick=argc>2&&string(argv[2])=="quick";
        samples=fopen("samples.csv","wx");summary=fopen("stats.csv","wx");
        require(samples&&summary,"new output directory required");
        fprintf(samples,"test,bytes,index,us\n");fprintf(summary,"test,bytes,n,p50_us,p95_us\n");
        ComPtr<IDXGIFactory4> factory;HR(CreateDXGIFactory1(IID_PPV_ARGS(&factory)));
        ComPtr<IDXGIAdapter1> amd;DXGI_ADAPTER_DESC1 info{};
        for(UINT i=0;;i++){
            HR(factory->EnumAdapters1(i,&amd));HR(amd->GetDesc1(&info));
            if(info.VendorId==0x1002&&wcsstr(info.Description,L"9060"))break;
            amd.Reset();
        }
        HR(D3D12CreateDevice(amd.Get(),D3D_FEATURE_LEVEL_12_0,IID_PPV_ARGS(&dev)));
        D3D12_FEATURE_DATA_D3D12_OPTIONS16 opt{};
        auto hr=dev->CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS16,&opt,sizeof(opt));
        ComPtr<IDXGIAdapter3> gpu;HR(amd.As(&gpu));DXGI_QUERY_VIDEO_MEMORY_INFO local{};
        HR(gpu->QueryVideoMemoryInfo(0,DXGI_MEMORY_SEGMENT_GROUP_LOCAL,&local));
        printf("adapter=%ls vram=%zu MiB budget=%llu MiB options16=%08x upload=%d reverse=%d\n",
          info.Description,info.DedicatedVideoMemory/MiB,local.Budget/MiB,unsigned(hr),opt.GPUUploadHeapSupported,rev);
        const string suite=argc>2?argv[2]:"full";
        if(suite=="local"||suite=="bridge"||suite=="regions"){
            if(suite=="local")localMemory();
            else if(suite=="bridge")bridgeMemory();
            else uploadRegions();
            fclose(summary);fclose(samples);return 0;
        }
        if(!quick){hostTests();driveTest('C');driveTest('D');contention();}
        Lane gfx(D3D12_COMMAND_LIST_TYPE_DIRECT),copy(D3D12_COMMAND_LIST_TYPE_COPY),compute(D3D12_COMMAND_LIST_TYPE_COMPUTE);
        Convert cv;Draw draw;
        if(!quick)dependent(gfx);
        if(!quick&&!rev)transfer(copy,gfx);
        vector<unsigned> sizes={64,128,256,512,1024};
        if(rev)reverse(sizes.begin(),sizes.end());
        for(auto n:sizes)paths(gfx,compute,cv,draw,n,quick);
        if(!quick&&rev)transfer(copy,gfx);
        fclose(summary);fclose(samples);return 0;
    }catch(const exception& e){fprintf(stderr,"error: %s\n",e.what());return 1;}
}
