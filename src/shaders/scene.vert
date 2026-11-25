attribute vec3 position, normal;
attribute vec2 uv;
attribute float material;
attribute vec4 tangent;
varying vec4 T;
attribute vec2 noise_uv;
varying vec2 V;
uniform mat4 matrix;
varying vec3 P, N;
varying vec2 U;
varying float M;
void main() {
    T = tangent;
    V = noise_uv;
    P = position;
    N = normal;
    U = uv;
    M = material;
    gl_Position = matrix * vec4(position, 1.);
}
