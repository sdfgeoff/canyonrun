#version 330 core
in vec2 uv;
uniform sampler2D frame, depth;
uniform vec3 motion;
out vec4 color;
float rangeAt(vec2 p) {
  return .2 / (1. - texture(depth, p).r * (1. - .2 / 1500.));
}
void main() {
  vec2 pixels = vec2(textureSize(frame, 0));
  vec4 src = texture(frame, uv);
  vec3 c = src.rgb;
  float z = rangeAt(uv);
  // Project camera translation into the local viewport for a 1/115 s
  // exposure. Reject aircraft and the opposite side of depth breaks.
  vec2 streak = ((uv - .5) * motion.z - motion.xy * .5) / (145. * max(z, 1.));
  float speed = length(streak * pixels);
  if (src.a > .9 && speed > 1. && z < 142.) {
    streak *= min(1., pixels.y * .038 / speed);
    vec3 sum = c;
    float total = 1.;
    for (int i = -5; i <= 5; i++) {
      if (i == 0)
        continue;
      vec2 pos = uv + streak * (float(i) * .1);
      vec4 sampleColor = texture(frame, pos);
      float w = sampleColor.a *
                (1. - smoothstep(.05, .28, abs(rangeAt(pos) - z) / z));
      sum += sampleColor.rgb * w;
      total += w;
    }
    c = mix(c, sum / total, smoothstep(1., 4., speed));
  }
  // Pair opposite samples to reject slopes and distant silhouettes.
  if (z < 210.) {
    float sum = 0.;
    float reach = clamp(pixels.y * .011 * 48. / z, 2., 17.);
    for (int i = 0; i < 7; i++) {
      float a = float(i) * 2.4;
      vec2 d = vec2(cos(a), sin(a)) * reach * (.28 + .14 * float(i)) / pixels;
      vec2 delta = z - vec2(rangeAt(uv + d), rangeAt(uv - d));
      float span = length(d) * z;
      vec2 valid = 1. - smoothstep(vec2(1.15), vec2(4.85), abs(delta) / span);
      sum +=
          clamp((delta.x + delta.y) * valid.x * valid.y / span - .15, 0., 1.);
    }
    c *= 1. - sum * .035 * (1. - smoothstep(93., 210., z));
  }
  color = vec4(c, 1.);
}
