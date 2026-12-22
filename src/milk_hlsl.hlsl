[[vk::binding(1,0)]] Texture2D<float4> md_history;
[[vk::binding(2,0)]] SamplerState md_linear;
[[vk::binding(3,0)]] SamplerState md_wrap;
[[vk::binding(4,0)]] SamplerState md_point;
[[vk::binding(5,0)]] SamplerState md_point_wrap;
#define tex2D(S,U) S(U)
#define tex3D(S,U) S(U)
#define tex2d tex2D
#define tex3d tex3D
#define GetMain(U) sampler_main(U).xyz
#define GetPixel(U) sampler_main(U).xyz
#define GetBlur1(U) (sampler_blur1(U).xyz*(blur1_max-blur1_min)+blur1_min)
#define GetBlur2(U) (sampler_blur2(U).xyz*(blur2_max-blur2_min)+blur2_min)
#define GetBlur3(U) (sampler_blur3(U).xyz*(blur3_max-blur3_min)+blur3_min)
#define _qa qa
#define _qb qb
#define _qc qc
#define _qd qd
#define _qe qe
#define _qf qf
#define _qg qg
#define _qh qh
// Scalar normalization is unambiguous in GLSL but not in shaderc HLSL.
float md_normalize(float v) { return sign(v); }
float2 md_normalize(float2 v) { return normalize(v); }
float3 md_normalize(float3 v) { return normalize(v); }
float4 md_normalize(float4 v) { return normalize(v); }
#define normalize md_normalize
// TEXTURES
#define PI 3.14159265359
#define M_PI PI
#define M_PI_2 6.28318530718
#define M_INV_PI_2 0.159154943091895
#define lum(X) dot((X),float3(0.32,0.49,0.29))
float4 md_random(float2 p) {
    return frac(sin(dot(p,float2(12.9898,78.233))+float4(0.,2.,4.,6.))*43758.5453);
}
float4 main(float4 coords:TEXCOORD0,float4 audio_in:TEXCOORD1,float4 info:TEXCOORD2,
 float4 qa_in:TEXCOORD3,float4 qb_in:TEXCOORD4,float4 qc_in:TEXCOORD5,float4 qd_in:TEXCOORD6,
 float4 qe_in:TEXCOORD7,float4 qf_in:TEXCOORD8,float4 qg_in:TEXCOORD9,float4 qh_in:TEXCOORD10,float4 attenuated:TEXCOORD11,float4 md_fx:TEXCOORD12,
 float4 md_preset:TEXCOORD13,float4 md_frame:TEXCOORD14,float4 b12:TEXCOORD15,float4 b3:TEXCOORD16,float4 md_clock:TEXCOORD17):SV_Target {
 // Shaders may assign q registers locally without changing per-frame state.
 float4 qa=qa_in,qb=qb_in,qc=qc_in,qd=qd_in,qe=qe_in,qf=qf_in,qg=qg_in,qh=qh_in;
 float2 uv=coords.xy, uv_orig=coords.zw;
 float4 texsize=float4(info.xy,1./info.xy);
 float time=info.z, fps=md_clock.x, progress=md_clock.y, frame=audio_in.w;
 float bass=audio_in.x,mid=audio_in.y,treb=audio_in.z;
 float bass_att=attenuated.x,mid_att=attenuated.y,treb_att=attenuated.z,vol=(bass+mid+treb)*0.333;
 float vol_att=attenuated.w;
 float2 ar=info.xy/max(info.x,info.y);
 float4 aspect=float4(ar,1./ar);
 float2 md_position=(uv_orig-.5)*ar;
 float rad=length(md_position)*2./length(ar);
 float ang=atan2(-md_position.y,md_position.x);
 if(ang<0.)ang+=2.*PI;
 float4 rand_frame=any(md_preset) ? md_frame : md_random(float2(frame,0.123));
 float4 rand_preset=any(md_preset) ? md_preset : md_random(float2(2.71,3.14));
 float4 roam_cos=0.5+0.5*cos(time*float4(.329,1.293,5.070,20.051)+float4(1.2,3.9,2.5,5.4));
 float4 roam_sin=0.5+0.5*sin(time*float4(.329,1.293,5.070,20.051)+float4(1.2,3.9,2.5,5.4));
 float4 slow_roam_cos=0.5+0.5*cos(time*float4(.0050,.0085,.0133,.0217)+float4(2.7,5.3,4.5,3.8));
 float4 slow_roam_sin=0.5+0.5*sin(time*float4(.0050,.0085,.0133,.0217)+float4(2.7,5.3,4.5,3.8));
 float mip_x=log2(info.x), mip_y=log2(info.y), mip_avg=(mip_x+mip_y)*.5;
 float2 mip_xy=float2(mip_x,mip_y);
 float blur1_min=b12.x, blur1_max=b12.y, blur2_min=b12.z, blur2_max=b12.w, blur3_min=b3.x, blur3_max=b3.y;
 float3 hue_shader=0.75+0.25*sin(time+float3(0.,2.,4.));
 float3 ret=0.;
 // USER_BODY
 return float4(ret,1.);
}
