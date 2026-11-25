#ifdef GL_ES
precision highp float;
#endif
void main() {
    float z = gl_FragCoord.z;
    vec2 m = clamp(vec2(z, z * z), 0., 1.);
    vec2 hi = floor(m * 255.) / 255.;
    gl_FragColor = vec4(hi, (m - hi) * 255.);
}
