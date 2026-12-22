#define GL_SILENCE_DEPRECATION
#include <OpenGL/OpenGL.h>
#include <OpenGL/gl3.h>
#include <projectM-4/projectM.h>
#include <chrono>
#include <fstream>
#include <iostream>
#include <vector>
#include <cmath>

constexpr int W=640,H=360,N=360;
int main(int argc,char** argv){
    if(argc!=4) return 1;
    std::vector<float> audio(N*1600);
    if(!std::ifstream(argv[2],std::ios::binary).read(reinterpret_cast<char*>(audio.data()),audio.size()*4))return 2;
    CGLPixelFormatAttribute attrs[]={kCGLPFAOpenGLProfile,(CGLPixelFormatAttribute)kCGLOGLPVersion_GL4_Core,kCGLPFAAccelerated,(CGLPixelFormatAttribute)0};
    CGLPixelFormatObj fmt;GLint nf;CGLContextObj ctx;
    if(CGLChoosePixelFormat(attrs,&fmt,&nf)||!nf||CGLCreateContext(fmt,nullptr,&ctx)||CGLSetCurrentContext(ctx))return 3;
    std::cerr<<glGetString(GL_RENDERER)<<" "<<glGetString(GL_VERSION)<<"\n";
    GLuint fb,tex;
    glGenFramebuffers(1,&fb);glBindFramebuffer(GL_FRAMEBUFFER,fb);
    glGenTextures(1,&tex);glBindTexture(GL_TEXTURE_2D,tex);
    glTexImage2D(GL_TEXTURE_2D,0,GL_RGBA8,W,H,0,GL_RGBA,GL_UNSIGNED_BYTE,nullptr);
    glFramebufferTexture2D(GL_FRAMEBUFFER,GL_COLOR_ATTACHMENT0,GL_TEXTURE_2D,tex,0);
    if(glCheckFramebufferStatus(GL_FRAMEBUFFER)!=GL_FRAMEBUFFER_COMPLETE)return 4;
    auto p=projectm_create();if(!p)return 5;
    projectm_set_preset_switch_failed_event_callback(p,[](const char*,const char* msg,void*){std::cerr<<msg<<"\n";std::exit(6);},nullptr);
    const char* paths[]={"examples/textures"};
    projectm_set_texture_search_paths(p,paths,1);
    projectm_set_window_size(p,W,H);projectm_set_preset_locked(p,true);
    projectm_set_fps(p,60);projectm_set_frame_time(p,0);
    // TimeKeeper samples a random preset duration even when switching is locked.
    projectm_set_easter_egg(p,0.0001f);
    projectm_set_preset_duration(p,30.);
    projectm_load_preset_file(p,argv[1],false);
    bool capture=std::string(argv[3])!="-";
    std::ofstream out;if(capture)out.open(argv[3],std::ios::binary);
    std::vector<char> pixels(W*H*4);
    for(int i=0;i<N;i++){
        auto t=std::chrono::steady_clock::now();
        projectm_set_frame_time(p,i/60.);
        projectm_pcm_add_float(p,audio.data()+i*1600,800,PROJECTM_STEREO);
        projectm_opengl_render_frame_fbo(p,fb);
        glFinish();
        const double ms=std::chrono::duration<double,std::milli>(std::chrono::steady_clock::now()-t).count();
        if(std::abs(projectm_get_last_frame_time(p)-i/60.)>0.0001)return 7;
        if(!capture)std::cout<<ms<<"\n";
        else{
            glBindFramebuffer(GL_READ_FRAMEBUFFER,fb);
            glReadPixels(0,0,W,H,GL_RGBA,GL_UNSIGNED_BYTE,pixels.data());
            for(int y=H-1;y>=0;y--)out.write(&pixels[y*W*4],W*4);
            if(!out)return 8;
        }
    }
    projectm_destroy(p);
    CGLSetCurrentContext(nullptr);CGLDestroyContext(ctx);CGLDestroyPixelFormat(fmt);
}
