// Synthetic data only. All durations (including single dependent loads) in us.
#pragma once
#define NOMINMAX
#include <windows.h>
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstring>
#include <numeric>
#include <random>
#include <vector>
#include <string>
#include <stdexcept>
using namespace std;
constexpr unsigned MiB=1024*1024;
inline void require(bool ok, const char* msg) { if(!ok) throw runtime_error(msg); }
inline double now(){
    static double scale=[](){LARGE_INTEGER f;QueryPerformanceFrequency(&f);return 1e6/f.QuadPart;}();
    LARGE_INTEGER x;QueryPerformanceCounter(&x);return x.QuadPart*scale;
}
static FILE* samples;
static FILE* summary;
static volatile uint64_t keep;
static bool rev;
void report(string name,unsigned bytes,vector<double> v){
    require(!v.empty(),"no samples");
    for(size_t i=0;i<v.size();++i) fprintf(samples,"%s,%u,%zu,%.7f\n",name.c_str(),bytes,i,v[i]);
    sort(v.begin(),v.end());
    fprintf(summary,"%s,%u,%zu,%.7f,%.7f\n",name.c_str(),bytes,v.size(),v[(v.size()-1)/2],v[(v.size()*95+99)/100-1]);
    fflush(summary);fflush(samples);
}
template<class F> void measure(string name,unsigned bytes,int count,F fn,int repeat=1){
    vector<double> v;
    for(int j=-5;j<count;j++){
        double t=now();
        for(int k=0;k<repeat;k++)fn();
        double dt=now()-t;
        if(j>=0)v.push_back(dt/repeat);
    }
    report(name,bytes,v);
}
struct Entry {
    uint64_t addr, gpu, fence;
    uint32_t version, flags;
};
static_assert(sizeof(Entry)==32);
__declspec(noinline) void tableOp(Entry* tab,const uint32_t* order,int n,bool update){
    uint64_t sum=0;
    for(int i=0;i<n;i++){
        auto& e=tab[order[i]];
        if(update){e.flags^=1;e.version++;e.fence+=3;}
        sum+=e.version+e.fence+e.flags+(e.addr^e.gpu);
    }
    keep=sum;
}
__declspec(noinline) void chase(uint32_t* ring,int count){
    uint32_t i=0; for(int j=0;j<count;j++) i=ring[i]; keep=i;
}
void hostTests(){
    mt19937 rng(47);
    vector<uint32_t> a(64*MiB/4),b(a.size());
    for(auto& x:a)x=rng();
    for(unsigned n:{65536u,MiB,4*MiB,64*MiB})
        measure("ram_copy",n,31,[&]{memcpy(b.data(),a.data(),n);keep=b[n/8];},max(1u,MiB/n));
    vector<uint32_t> order(64*MiB/64);
    iota(order.begin(),order.end(),0);shuffle(order.begin(),order.end(),rng);
    for(size_t i=0;i<order.size();i++)a[order[i]*16]=order[(i+1)%order.size()]*16;
    measure("ram_chain_131072",64*MiB,31,[&]{chase(a.data(),131072);},1);
    const int pages=4679*16;
    vector<Entry> table(pages);
    order.resize(pages);iota(order.begin(),order.end(),0);shuffle(order.begin(),order.end(),rng);
    for(auto& e:table)e={rng(),rng(),rng(),1,1};
    for(int count:{1024,pages}){
        for(bool update:{false,true})measure(update?"meta_write":"meta_read",32*count,61,
            [&]{tableOp(table.data(),order.data(),count,update);},count==1024?64:4);
    }
}
void driveTest(char drive){
    // Only our unique disposable file. No existing file can be opened here.
    require(drive=='C'||drive=='D',"unsafe drive");
    string dir=drive=='C'?string(getenv("USERPROFILE")):string(".");
    if(drive=='C')require(dir.size()>3 && dir.substr(0,3)=="C:\\","profile drive");
    string path=dir+"\\hw01-"+to_string(GetCurrentProcessId())+"-"+to_string(GetTickCount64())+".tmp";
    HANDLE h=CreateFileA(path.c_str(),GENERIC_READ|GENERIC_WRITE,0,nullptr,CREATE_NEW,
        FILE_FLAG_NO_BUFFERING|FILE_FLAG_DELETE_ON_CLOSE,nullptr);
    require(h!=INVALID_HANDLE_VALUE,"scratch create");
    const DWORD size=64*MiB; vector<uint32_t> offsets;
    auto mem=(uint32_t*)VirtualAlloc(nullptr,size,MEM_RESERVE|MEM_COMMIT,PAGE_READWRITE);
    require(mem!=nullptr,"VirtualAlloc");
    mt19937 rng(485);for(unsigned i=0;i<size/4;i++)mem[i]=rng();
    DWORD done;
    require(WriteFile(h,mem,size,&done,nullptr)&&done==size&&FlushFileBuffers(h),"write scratch");
    for(unsigned n:{4096u,65536u,MiB,4*MiB}){
        offsets.resize(size/n);iota(offsets.begin(),offsets.end(),0);shuffle(offsets.begin(),offsets.end(),rng);
        size_t idx=0;
        measure(string("read_")+drive,n,n>=MiB?31:101,[&]{
            LARGE_INTEGER pos{};pos.QuadPart=offsets[idx++%offsets.size()]*n;
            require(SetFilePointerEx(h,pos,nullptr,FILE_BEGIN)&&ReadFile(h,mem,n,&done,nullptr)&&done==n,"read scratch");
        });
    }
    CloseHandle(h);VirtualFree(mem,0,MEM_RELEASE);
}
