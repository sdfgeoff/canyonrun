uniform sampler2D tight, mediumGlow, spread, veil;
in vec2 uv;
uniform sampler2D frame, depth;
uniform float viewDistance, focal;
out vec4 color;
float rangeAt(vec2 p) {
  return .2 / (1. - texture(depth, p).r * (1. - .2 / viewDistance));
}
// Trace the tangent of a high-contrast edge. Skip flat interiors and
// keep the reconstruction within its local range of luminance.
float luma(vec3 c) { float y=dot(c,vec3(.27,.65,.08));return y/(.20+y); }
vec3 smoothEdge(vec3 center, vec2 px) {
  vec2 halfStep = px * .59;
  float a = luma(texture(frame, uv - halfStep).rgb);
  float b = luma(texture(frame, uv + vec2(halfStep.x, -halfStep.y)).rgb);
  float c = luma(texture(frame, uv + vec2(-halfStep.x, halfStep.y)).rgb);
  float d = luma(texture(frame, uv + halfStep).rgb);
  float low = min(min(a, b), min(c, d));
  float high = max(max(a, b), max(c, d));
  float contrast = high - low;
  if (contrast < max(.068, high * .134))
    return center;
  vec2 dir = vec2(c + d - a - b, a + c - b - d);
  dir = px *
        clamp(dir / (.073 + min(abs(dir.x), abs(dir.y))), vec2(-4.), vec2(4.));
  vec3 mid = .5 * (texture(frame, uv + dir * .18).rgb +
                   texture(frame, uv - dir * .18).rgb);
  vec3 wide = mid * .5 + .25 * (texture(frame, uv + dir * .47).rgb +
                                texture(frame, uv - dir * .47).rgb);
  float y = luma(wide);
  return mix(center, (y < low || y > high) ? mid : wide, .84);
}
void main() {
  vec2 pixels = vec2(textureSize(frame, 0));
  vec3 c = smoothEdge(texture(frame, uv).rgb, 1. / pixels);
  float z = rangeAt(uv);
  // Look at both horizons along each screen direction. Opposite
  // sines cancel on slopes. Reject foreground silhouettes before adding
  // the pair, and convert metres to pixels with this camera's focal length.
  if (z < 340.) {
    float sum=0.;
    float reach=clamp(focal*3.6/z,4.,pixels.y*.044);
    for (int i=0;i<8;i++) {
      float theta=float(i)*2.4;
      vec2 d=round(vec2(cos(theta),sin(theta))*max(1.,reach*(.09+.125*float(i))));
      vec2 offset=d/pixels;
      vec2 depths=vec2(rangeAt(uv+offset),rangeAt(uv-offset));
      vec2 dz=z-depths;
      vec2 run=length(d)*depths/focal;
      vec2 sine=dz*inversesqrt(dz*dz+run*run);
      float bend=clamp(sine.x+sine.y-.08,0.,1.);
      float separation=max(abs(dz.x),abs(dz.y));
      sum+=bend*(1.-smoothstep(1.7,6.,separation));
    }
    c*=1.-sum*.09*(1.-smoothstep(155.,340.,z));
  }
  vec3 glow=.34*texture(tight,uv).rgb+.28*texture(mediumGlow,uv).rgb
           +.22*texture(spread,uv).rgb+.16*texture(veil,uv).rgb;
  color = vec4(tonemap(c*.90 + glow*.09), 1.);
}
