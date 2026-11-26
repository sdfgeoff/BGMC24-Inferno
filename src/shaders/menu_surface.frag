#ifdef GL_ES
precision highp float;
#endif
varying vec3 P,N;
varying vec2 U;
varying vec4 T;
uniform vec4 lamp, lampColor, finish;
uniform sampler2D surface, normalMap, stripes;

vec3 linearColor(vec3 rgb) {
    return pow((rgb + .055) / 1.055, vec3(2.4));
}
void main() {
    if (finish.w > 1.5) {
        gl_FragColor = vec4(finish.rgb, 1.);
        return;
    }
    vec2 uv = vec2(U.x, -U.y);
    vec3 normal = normalize(N);
    vec3 albedo;
    if (finish.w < .5) {
        albedo = finish.rgb * mix(vec3(.8),linearColor(texture2D(surface,uv).rgb),.20);
        vec3 bump = texture2D(normalMap,uv).xyz * 2. - 1.;
        vec3 tangent = normalize(T.xyz);
        normal = normalize(normal + .16 * (bump.x*tangent + bump.y*T.w*cross(normal,tangent)));
    } else {
        albedo = linearColor(texture2D(stripes,uv).rgb);
    }
    vec3 ray = lamp.xyz - P;
    float power = lamp.w * max(dot(normal,normalize(ray)),0.) / max(0.01,39.4784 * dot(ray,ray));
    vec3 lit = albedo * lampColor.rgb * power;
    gl_FragColor = vec4(max(vec3(0.),1.055*pow(lit,vec3(1./2.4))-.055),1.);
}
