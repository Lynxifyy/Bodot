// Regenerate: glslangValidator -V scene3d.vert -o scene3d.vert.spv
#version 450

layout(set = 0, binding = 0, std140) uniform DrawData {
    mat4 mvp;
    vec4 tint;
} draw;

layout(location = 0) in vec3 in_position;
layout(location = 1) in vec3 in_normal;
layout(location = 2) in vec4 in_color;
layout(location = 3) in vec2 in_uv;

layout(location = 0) out vec4 v_color;

void main() {
    gl_Position = draw.mvp * vec4(in_position, 1.0);
    v_color = in_color * draw.tint;
}
