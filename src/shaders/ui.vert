#version 330 core
layout(location = 0) in vec2 p;
layout(location = 1) in vec2 tex;
layout(location = 2) in vec4 c;
out vec4 col;
out vec2 uv;
uniform vec2 size;

void main() {
  gl_Position = vec4(p / size * vec2(2., -2.) + vec2(-1., 1.), 0., 1.);
  col = c;
  uv = tex;
}
