#ifdef GL_ES
precision highp float;
#endif
varying vec2 U;
uniform sampler2D atlas;
uniform vec4 axis;
vec2 moments(float offset) {
    vec4 s = texture2D(atlas, U + axis.xy * offset);
    return s.rg + s.ba / 255.;
}
void main() {
    vec2 m = (moments(-3.) + 6. * moments(-2.) + 15. * moments(-1.) + 20. * moments(0.) +
              15. * moments(1.) + 6. * moments(2.) + moments(3.)) /
             64.;
    vec2 hi = floor(m * 255.) / 255.;
    gl_FragColor = vec4(hi, (m - hi) * 255.);
}
