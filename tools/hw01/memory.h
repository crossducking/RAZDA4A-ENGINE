// HW-02. Keep COPY wall-only control separate from timestamp-instrumented
// lists. A timestamp is taken on the queue it describes, never on a proxy.
#pragma once
namespace hw02 {
constexpr UINT capacity=256*MiB;

void recordCopy(Lane& lane,Buf& dst,Buf& src,UINT bytes,UINT region){
    require(region && bytes%region==0,"invalid copy regions");
    auto l=lane.begin();
    for(UINT offset=0;offset<bytes;offset+=region)
        l->CopyBufferRegion(dst.Get(),offset,src.Get(),offset,region);
    lane.end();
}
void init(void* dst,UINT bytes){
    uint32_t seed=1234567;
    auto p=static_cast<uint32_t*>(dst);
    for(UINT i=0;i<bytes/4;i++){
        seed^=seed<<13;seed^=seed>>17;seed^=seed<<5;
        p[i]=seed;
    }
}
void checkCopy(Lane& q,Buf& rd,Buf& b,const void* expected,UINT n){
    recordCopy(q,rd,b,n,n);
    q.run();
    auto p=mapBuf(rd.Get(),n);
    require(memcmp(expected,p,n)==0,"GPU copy verification failed");
    rd->Unmap(0,nullptr);
}
// Use the same pre-recorded list for all samples. The paired wall time
// includes ResolveQueryData and fence. Mapping timestamps is outside it.
void timedCopy(Lane& q,const string& name,UINT key){
    vector<double> wall,gpu;
    for(int i=-6;i<41;i++){
        const double t=now();q.run();const double dt=now()-t;
        if(i>=0){
            wall.push_back(dt);
            if(q.times)gpu.push_back(q.gpu());
        }
    }
    report(name+"_wall",key,wall);
    if(q.times)report(name+"_gpu",key,gpu);
}
}

void localMemory(){
    using namespace hw02;
    D3D12_FEATURE_DATA_D3D12_OPTIONS3 caps{};
    const HRESULT opt=dev->CheckFeatureSupport(D3D12_FEATURE_D3D12_OPTIONS3,&caps,sizeof(caps));
    const bool copyTime=SUCCEEDED(opt)&&caps.CopyQueueTimestampQueriesSupported;
    printf("COPY timestamps=%d options3=%08x\n",copyTime,unsigned(opt));
    Lane control(D3D12_COMMAND_LIST_TYPE_COPY),cp(D3D12_COMMAND_LIST_TYPE_COPY,copyTime);
    Lane direct(D3D12_COMMAND_LIST_TYPE_DIRECT);
    auto a=buffer(capacity),b=buffer(capacity);
    auto up=buffer(capacity,D3D12_HEAP_TYPE_UPLOAD),rd=buffer(capacity,D3D12_HEAP_TYPE_READBACK);
    vector<uint32_t> src(capacity/4);init(src.data(),capacity);
    auto p=mapBuf(up.Get());memcpy(p,src.data(),capacity);_mm_sfence();
    recordCopy(control,a,up,capacity,capacity);control.run();
    memset(p,0,capacity);_mm_sfence();up->Unmap(0,nullptr);
    vector<UINT> sizes={4096,65536,MiB,4*MiB,16*MiB,32*MiB,64*MiB,128*MiB,256*MiB};
    vector<UINT> regions={4*MiB,16*MiB,32*MiB,64*MiB,128*MiB,256*MiB};
    vector<pair<string,Lane*>> queues={{"copy_plain",&control},{"direct",&direct}};
    if(copyTime)queues.push_back({"copy_marked",&cp});
    if(rev){reverse(sizes.begin(),sizes.end());reverse(regions.begin(),regions.end());reverse(queues.begin(),queues.end());}
    for(int step:{0,1}){
        bool batch=(step!=0)!=rev;
        for(UINT block:batch?regions:sizes){
            UINT n=batch?capacity:block;
            for(auto& [name,q]:queues){
                // Poison the destination outside the interval for each layout.
                recordCopy(control,b,up,n,n);control.run();
                recordCopy(*q,b,a,n,block);
                timedCopy(*q,(batch?"stream_":"single_")+name,block);
                checkCopy(control,rd,b,src.data(),n);
            }
        }
    }
    printf("local exact, queues=%zu, region sizes=%zu\n",queues.size(),regions.size());
}

void bridgeMemory(){
    using namespace hw02;
    Lane q(D3D12_COMMAND_LIST_TYPE_COPY);
    constexpr UINT cap=64*MiB;
    auto up=buffer(cap,D3D12_HEAP_TYPE_UPLOAD),gpu=buffer(cap),rd=buffer(cap,D3D12_HEAP_TYPE_READBACK);
    vector<uint32_t> src(cap/4),dst(cap/4);
    init(src.data(),cap);
    auto in=mapBuf(up.Get());
    vector<UINT> sizes={4096,65536,MiB,4*MiB,16*MiB,64*MiB};
    if(rev)reverse(sizes.begin(),sizes.end());
    for(UINT n:sizes){
        // Snapshot CPU data into upload memory for each submission.
        recordCopy(q,gpu,up,n,n);
        measure("ram_vram",n,41,[&]{
            memcpy(in,src.data(),n);_mm_sfence();q.run();
        });
        checkCopy(q,rd,gpu,src.data(),n);
        // READBACK can remain mapped, but the CPU only reads after the fence.
        auto out=mapBuf(rd.Get(),n);
        measure("vram_ram",n,41,[&]{
            q.run();memcpy(dst.data(),out,n);keep=dst[n/8];
        });
        require(!memcmp(src.data(),dst.data(),n),"readback mismatch");
        // A single hot 4 KiB memcpy can be shorter than one QPC tick.
        // Time >= 1 MiB of repeated reads and divide by the repeat count.
        measure("readback_ram",n,41,[&]{memcpy(dst.data(),out,n);keep=dst[n/8];},max(1u,MiB/n));
        // Two distinct PCIe transfers and one host wait. COPY uses two lists
        // submitted in order so the buffer decays to COMMON between executes.
        Lane back(D3D12_COMMAND_LIST_TYPE_COPY);
        recordCopy(back,rd,gpu,n,n);
        recordCopy(q,gpu,up,n,n);
        auto roundTrip=[&](bool separate){
            src[0]^=0x1337;memcpy(in,src.data(),n);_mm_sfence();
            if(separate)q.run();else q.send();
            if(!separate)HR(back.q->Wait(q.f.Get(),q.id));
            back.run();memcpy(dst.data(),out,n);keep=dst[0];
            require(dst[0]==src[0],"stale roundtrip");
        };
        for(bool order:{false,true}){
            bool separate=order!=rev;
            measure(separate?"roundtrip_cpu_wait":"roundtrip_queue_wait",n,41,[&]{roundTrip(separate);});
            require(!memcmp(src.data(),dst.data(),n),"roundtrip mismatch");
        }
        rd->Unmap(0,nullptr);
    }
    up->Unmap(0,nullptr);
    printf("bridge exact, sizes=%zu\n",sizes.size());
}

// Compare the same payload, one fence, and either one contiguous region or
// a series of adjacent 64 KiB regions. This is not a replay of texture copies.
void uploadRegions(){
    using namespace hw02;
    constexpr unsigned cap=64*MiB;
    Lane cp(D3D12_COMMAND_LIST_TYPE_COPY),direct(D3D12_COMMAND_LIST_TYPE_DIRECT);
    auto up=buffer(cap,D3D12_HEAP_TYPE_UPLOAD),gpu=buffer(cap),rd=buffer(cap,D3D12_HEAP_TYPE_READBACK);
    vector<uint32_t> src(cap/4);init(src.data(),cap);
    auto p=mapBuf(up.Get());
    vector<UINT> sizes={MiB,4*MiB,16*MiB,32*MiB,64*MiB};
    vector<pair<string,Lane*>> queues={{"copy",&cp},{"direct",&direct}};
    if(rev){reverse(sizes.begin(),sizes.end());reverse(queues.begin(),queues.end());}
    for(UINT n:sizes)for(auto& [name,q]:queues){
        vector<double> wall[2],prep[2],submit[2];
        for(int k=0;k<96;k++){
            const bool many=((k%4==1)||(k%4==2))!=rev;
            src[0]++;src[n/4-1]^=src[0];
            const double start=now();
            memcpy(p,src.data(),n);_mm_sfence();
            const double written=now();
            recordCopy(*q,gpu,up,n,many?65536:n);
            const double queued=now();
            q->run();
            const double finished=now();
            if(k>=12){
                wall[many].push_back(finished-start);prep[many].push_back(queued-written);
                submit[many].push_back(finished-queued);
            }
            if(k==94||k==95)checkCopy(cp,rd,gpu,src.data(),n);
        }
        for(int i:{0,1}){
            string prefix=name+(i?"_split":"_one");
            report(prefix+"_e2e",n,wall[i]);report(prefix+"_record",n,prep[i]);report(prefix+"_submit",n,submit[i]);
        }
    }
    up->Unmap(0,nullptr);
    printf("regions exact, sizes=%zu\n",sizes.size());
}
