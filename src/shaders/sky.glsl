// Noise in a horizontal weather layer. A second sample towards the sun
// estimates how much of the lit cloud shoulder is visible from below.
float billows(vec2 q) {
  mat2 turn=mat2(.8,.6,-.6,.8);
  float mass=noise(q);
  q=turn*q*2.17;
  mass+=.51*noise(q);
  q=turn*q*2.21;
  mass+=.27*noise(q);
  return mass;
}
vec3 atmosphere(vec3 ray) {
  float align=clamp(dot(ray,sun),0.,1.);
  float glare=pow(align,24.);
  vec3 sky=mix(fog*1.29,zenith,smoothstep(.045,.42,ray.y));
  sky+=sunlight*(.047*pow(align,5.)+.19*glare);
  // Keep the weather anchored in the world, including in the mirror.
  vec2 plane=(eye.xz+vec2(-8.,2.)*time+
              ray.xz*max(400.,2250.-eye.y)/max(.055,ray.y))/1700.;
  float cover=0.;
  if(cloudCover>0. && ray.y>.025) {
    vec2 q=plane+vec2(noise(plane*2.3),noise(plane*2.3+17.))*.21;
    float mass=billows(q);
    float fine=.125*noise(q*12.3)+.067*noise(q*27.1)+.031*noise(q*59.);
    float thickness=mass+fine+cloudCover-.59;
    cover=smoothstep(.91,1.17,thickness)*min(1.,cloudCover*12.)*
          smoothstep(.025,.17,ray.y);
    float density=max(0.,thickness-.95);
    float facing=mass-billows(q+sun.xz*.18);
    float silver=exp(-density*8.)*(.36+glare*2.);
    float lit=clamp(.56+1.9*facing+2.*(fine-.11)-density*.52,.05,1.);
    vec3 cloud=mix(dome*.74,cloudColor,lit*lit)+cloudColor*silver;
    sky=mix(sky,cloud,cover);
  }
  // Angular diameter of the disc plus circumsolar scatter.
  sky+=sunlight*(1.-cover)*(.46*pow(align,480.)+
       6.*(1.-smoothstep(.0035,.006,length(ray-sun))));
  vec2 d=ray.xz/max(length(ray.xz),.001);
  for (int l=0;l<3;l++) {
    vec2 q=d*7.+float(l)*39.;
    float ridge=.052+.128*noise(q)+.059*noise(q*3.)+
                .019*noise(q*13.)+.006*noise(q*48.)-float(l)*.043;
    // Ridge detail runs down each face instead of following the sky.
    vec2 stone=q*10.+vec2(ray.y*4.,ray.y*11.);
    float relief=noise(stone)-noise(stone+sun.xz*.5);
    vec3 layer=mix(fog,dome,float(l)*.29)*(.93+relief*.32-float(l)*.14);
    sky=mix(sky,layer,1.-smoothstep(ridge-.001,ridge+.001,ray.y));
  }
  return mix(fog,sky,smoothstep(-.012,.091,ray.y));
}
