#ifdef GL_ES
precision highp float;
#endif

varying vec3 P, N;
varying vec2 U, V;
uniform vec4 baseFinish, emission, properties, layers;
varying vec4 T;
uniform mat4 lamp_matrix;
uniform sampler2D shadowmap, surface, bump, lamps;
uniform vec4 eye, light, fixtures[32], fixtureColors[32];
vec3 linearize(vec3 c) { return mix(c / 12.92, pow((c + 0.055) / 1.055, vec3(2.4)), step(vec3(.04045), c)); }
vec3 displayColor(vec3 c) {
    return mix(12.92 * c, 1.055 * pow(max(c, 0.), vec3(1. / 2.4)) - 0.055,
               step(vec3(0.0031308), c));
}
// Softened inverse-square irradiance with a smooth, finite support.
float attenuation(float r2, float invRadius2) {
    float q = r2 * invRadius2;
    float taper = max(0., 1. - q * q);
    return taper * taper / (.5 + r2);
}

// Integrate one side of the closest approach. Squared sample spacing
// resolves the bright core even when the lamp has a long reach.
float halfIntegral(float extent, float closest2, float invRadius2) {
    float sum = 0.;
    for (int i = 0; i < 4; ++i) {
        float u = (float(i) + .5) * .25;
        float along = extent * u * u;
        sum += u * attenuation(closest2 + along * along, invRadius2);
    }
    return sum * extent * .5;
}

float hazeIntegral(vec3 offset, vec3 dir, float depth, float invRadius2) {
    float t = dot(offset, dir);
    vec3 perpendicular = offset - t * dir;
    float closest2 = dot(perpendicular, perpendicular);
    float halfChord = sqrt(max(0., 1. / invRadius2 - closest2));
    float start = max(-t, -halfChord);
    float end = min(depth - t, halfChord);
    if (start >= end) return 0.;
    // Signed antiderivative differences also cover a camera inside the sphere.
    return max(0., sign(end) * halfIntegral(abs(end), closest2, invRadius2)
                 - sign(start) * halfIntegral(abs(start), closest2, invRadius2));
}
void main() {
    vec3 ray = P - eye.xyz;
    float d = length(ray);
    vec3 dir = ray / max(d, 0.001);
    vec2 uv = vec2(U.x, -U.y), v = vec2(V.x, -V.y);
    vec3 baseTex = texture2D(surface, mix(uv, v, layers.x)).rgb;
    vec3 emitTex = texture2D(lamps, mix(uv, v, layers.y)).rgb;
    vec3 wall = baseFinish.rgb * mix(baseTex, linearize(baseTex), properties.z);
    vec3 emit = emission.rgb * emission.a * mix(emitTex, linearize(emitTex), properties.w);
    vec3 n = gl_FrontFacing ? -normalize(N) : normalize(N);
    if (properties.y > 0.) {
        vec3 raw = texture2D(bump, uv).rgb;
        vec3 mapped = mix(raw, linearize(raw), layers.z) * 2. - 1.;
        vec3 tangent = normalize(T.xyz - n * dot(n, T.xyz));
        vec3 bitangent = T.w * cross(normalize(N), tangent);
        vec3 perturbation = tangent * mapped.x + bitangent * mapped.y;
        n = normalize(n * mix(1., mapped.z, min(properties.y, 1.)) +
                      (gl_FrontFacing ? -1. : 1.) * properties.y * perturbation);
    }
    float ndl = max(0., dot(n, dir));
    float cosAngle = dot(normalize(light.yzw), dir);
    float visibility = cosAngle * smoothstep(0.5, 1., cosAngle) / (1. + d * d / 25.);
    float gloss = clamp(2. / max(.004, pow(baseFinish.a, 4.)) - 2., 1., 500.);
    vec3 specColor = mix(vec3(.04), wall, properties.x);
    wall *= 1. - properties.x;
    vec3 spec = specColor * pow(ndl, gloss) * (gloss + 2.) * .125;
    if (light.x > 0.5) {
        vec4 sc = lamp_matrix * vec4(P, 1.);
        vec3 lookup = sc.xyz / sc.w * 0.5 + 0.5;
        if (sc.w > 0. && lookup.x > 0. && lookup.y > 0. && lookup.x < 1. && lookup.y < 1.) {
            vec4 pair = texture2D(shadowmap, lookup.xy);
            vec2 moments = pair.rg + pair.ba / 255.;
            float variance = max(0.0005, moments.y - moments.x * moments.x);
            float delta = max(lookup.z - moments.x, 0.);
            visibility *= clamp((variance / (variance + delta * delta) - 0.7) / 0.3, 0., 1.);
        }
    }
    vec3 c = vec3(0.67186, 0.85714, 1.) * visibility * (0.8 * ndl * wall + spec) + emit;
    vec3 fixtureLight = vec3(0.);
    vec3 scatter = vec3(0.);
    for (int i = 0; i < 32; ++i) {
        vec4 lamp = fixtures[i];
        if (lamp.w <= 0.) continue;
        vec3 intensity = fixtureColors[i].rgb * lamp.w / 39.4784;
        vec3 toLamp = lamp.xyz - P;
        float r2 = dot(toLamp, toLamp);
        float normalizedR2 = r2 * fixtureColors[i].w;
        if (normalizedR2 < 1.) {
            vec3 L = toLamp * inversesqrt(max(.0001, r2));
            vec3 H = normalize(L - dir);
            float incidence = max(0., dot(-n, L));
            float highlight = pow(max(0., dot(-n, H)), gloss) * (gloss + 2.) * .012;
            float falloff = attenuation(r2, fixtureColors[i].w);
            fixtureLight += (wall + specColor * highlight) * (incidence * falloff * intensity);
        }
        if (eye.w > 0.) {
            scatter += intensity * eye.w * hazeIntegral(lamp.xyz - eye.xyz, dir, d, fixtureColors[i].w);
        }
    }
    c += fixtureLight + scatter;
    float horizon = 1. - smoothstep(80., 99., dot(ray, light.yzw));
    gl_FragColor = vec4(displayColor(max(vec3(0.), c * horizon)), 1.);
}
