#version 330 core
in vec4 col;
in vec2 uv;
uniform sampler2D atlas;
uniform bool maskTile;
out vec4 pixel;

void main() {
  if(maskTile){pixel=vec4(vec3(texture(atlas,uv).r),1.);return;}
  if (uv.x < 0.) { pixel = col; return; }
  // Signed distance spans +/-6 texels. Scale the edge by the physical
  // screen pixel footprint, including split-screen and UI zoom.
  float texels = abs(dFdy(uv.y)) * float(textureSize(atlas, 0).y);
  float dist = (texture(atlas, uv).r - 0.5) * 12.;
  float alpha = clamp(0.5 + dist / clamp(texels, 0.001, 12.), 0., 1.);
  pixel = vec4(col.rgb, col.a * alpha);
}
