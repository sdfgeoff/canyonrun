uniform sampler2D airMap;
uniform float airScale;

// Integrate to the actual fragment depth, including the fractional last
// interval. Clamp inside each row to avoid leaking across views or slices.
float airLight(float dist) {
  vec2 size = airScale * vec2(1., 1. / 3.);
  vec2 edge = .5 / vec2(textureSize(airMap, 0));
  vec2 uv = clamp(gl_FragCoord.xy / rect.zw * size, edge, size - edge);
  float t = clamp(dist * (12. / 208.), .001, 12.);
  float lit = 0.;
  for (int row = 0; row < 3; ++row) {
    if (t <= 4. * float(row)) break;
    vec4 weight = clamp(t - 4. * float(row) - vec4(0, 1, 2, 3), 0., 1.);
    lit += dot(textureLod(airMap, uv, 0.), weight);
    uv.y += size.y;
  }
  return lit / t;
}

vec3 applyFog(vec3 rgb) {
  float dist = length(eye - P);
  if (fogDensity <= 0.) return rgb;
  // Average exponential density along the segment. This stays continuous
  // as the camera looks from a high rim down into the mist and back out.
  vec2 h=max(vec2(0.),vec2(eye.y,P.y))*.027;
  vec2 density=exp(-h);
  float valley=abs(h.x-h.y)<.001 ? density.x : (density.x-density.y)/(h.y-h.x);
  float path=1.-exp(-dist/220.);
  float opticalDistance=.27*dist+88.*path;
  float haze=1.-exp(-pow(opticalDistance*fogDensity,1.56)*(.79+1.1*valley));
  float sunlit=airLight(dist);
  float mu=clamp(dot(-v,sun),0.,1.);
  float scatter=1.-exp(-min(dist,208.)*fogDensity);
  float phase=.063+.29*pow(mu,7.);
  vec3 shafts=sunlight*phase*scatter*sunlit*(.24+valley);
  vec3 air=mix(fog,dome,.38*(1.-sunlit)*(1.-path));
  return mix(rgb+shafts,air,haze);
}
