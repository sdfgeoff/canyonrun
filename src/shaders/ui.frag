#version 330 core
in vec4 col;
in vec2 uv;
uniform sampler2D atlas;
out vec4 pixel;

void main() {
  pixel = vec4(col.rgb, col.a * (uv.x < 0. ? 1. : texture(atlas, uv).r));
}
