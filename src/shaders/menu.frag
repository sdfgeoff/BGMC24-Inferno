#ifdef GL_ES
precision mediump float;
#endif
varying vec3 N;
varying vec2 U;
varying float M;
uniform sampler2D atlas;
void main() { gl_FragColor = texture2D(atlas, U) * vec4(N, M); }
