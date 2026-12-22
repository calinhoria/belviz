// Build against the same projectM Audio objects as the reference renderer.
#include "Audio/PCM.hpp"
#include <iostream>
int main() {
    libprojectM::Audio::PCM pcm;
    float samples[1600];
    unsigned frame=0;
    while (std::cin.read(reinterpret_cast<char*>(samples),sizeof samples)) {
        pcm.Add(samples,2,800);
        pcm.UpdateFrameAudioData(frame ? 1./60 : 0.,frame);
        auto a=pcm.GetFrameAudioData();
        float features[]={a.bass,a.mid,a.treb,a.bassAtt,a.midAtt,a.trebAtt,a.vol,a.volAtt};
        auto write=[](const float* data,int n){std::cout.write(reinterpret_cast<const char*>(data),sizeof(float)*n);};
        write(features,8);
        write(a.spectrumLeft.data(),512);
        write(a.spectrumRight.data(),512);
        write(a.waveformLeft.data(),480);
        write(a.waveformRight.data(),480);
        ++frame;
    }
    return frame==360 && std::cout ? 0 : 1;
}
