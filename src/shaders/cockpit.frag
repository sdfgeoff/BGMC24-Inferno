#ifdef GL_ES
precision highp float;
#endif
varying vec3 N;
varying vec2 U;
varying float M;
uniform sampler2D graph, noise;
void main() {
    vec3 c = N;
    if (M >= 6.)
        c *= M - 6.;
    else if (M >= 4.) {
        float t = texture2D(noise, fract(U)).r - (M - 4.) * 2.4 + 1.4 - N.r;
        c = mix(vec3(0.), vec3(0., 0.423, 0.508), clamp(t * 2., 0., 1.));
        c = mix(c, vec3(0.088, 0.602, 0.754), clamp((t - 0.5) / 0.182, 0., 1.));
        c = mix(c, vec3(1.), clamp((t - 0.682) / 0.159, 0., 1.));
    } else if (M >= 2.)
        c *= step(M - 2. + 0.0001, sqrt(texture2D(graph, fract(U)).r));
    gl_FragColor = vec4(c, 1.);
}
