#ifdef GL_ES
precision highp float;
#endif

varying vec3 P, N;
varying vec2 U, V;
varying float M;
varying vec4 T;
uniform mat4 lamp_matrix;
uniform sampler2D shadowmap, surface, bump, lamps, caution, plate, enamel, relief;
uniform vec4 eye, light, fixtures[12], fixtureColors[12];
vec3 linearize(vec3 c) { return pow((c + 0.055) / 1.055, vec3(2.4)); }
vec3 displayColor(vec3 c) {
    return mix(12.92 * c, 1.055 * pow(max(c, 0.), vec3(1. / 2.4)) - 0.055,
               step(vec3(0.0031308), c));
}
void main() {
    vec3 ray = P - eye.xyz;
    float d = length(ray);
    vec3 dir = ray / max(d, 0.001);
    vec2 uv = vec2(U.x, -U.y), v = vec2(V.x, -V.y);
    float material = floor(M + .5);
    float mat = mod(material, 8.);
    vec3 tex = texture2D(bump, v).rgb * 2. - 1.;
    bool metal = material >= 16. && (mat == 0. || mat == 4. || mat == 5.);
    vec2 finishUV = mat == 4. ? uv * vec2(.7, 1.) : uv * .55;
    if (metal) {
        vec4 slopes = texture2D(relief, finishUV);
        vec2 xy = (mat == 4. ? slopes.ba : slopes.rg) * 2. - 1.;
        tex = vec3(xy, sqrt(max(.001, 1. - dot(xy, xy))));
    }
    tex.x *= -1.;
    vec3 faceNormal = gl_FrontFacing ? -normalize(N) : normalize(N);
    vec3 tang = normalize(T.xyz);
    vec3 n = normalize(mix(
        faceNormal,
        normalize(tang * tex.x + T.w * cross(faceNormal, tang) * tex.y + faceNormal * tex.z),
        metal ? .85 : (mat < 1.5 ? (mat < 0.5 ? 0.25 : 0.3) : 0.)));
    float ndl = max(0., dot(n, dir));
    float cosAngle = dot(normalize(light.yzw), dir);
    float visibility = cosAngle * smoothstep(0.5, 1., cosAngle) / (1. + d * d / 25.);
    vec3 noise = linearize(texture2D(surface, v).rgb);
    vec3 wall = mix(vec3(0.8), noise, 0.2);
    vec3 emit = vec3(0.);
    if (mat > 1.5 && mat < 2.5)
        wall = linearize(texture2D(caution, uv).rgb);
    if (mat > 0.5 && mat < 1.5) {
        float mask = dot(texture2D(lamps, uv).rgb, vec3(.35, .45, .2));
        wall = mix(vec3(.8), linearize(texture2D(surface, uv).rgb), .2) + mask;
        emit = wall * mask;
    }
    if (material >= 16.) {
        vec3 panel = linearize(texture2D(plate, finishUV).rgb);
        if (mat == 0.) wall = panel * 1.5;
        if (mat == 4.) wall = linearize(texture2D(enamel, finishUV).rgb) * 1.55;
        if (mat == 5.) wall = panel * vec3(.68,.76,.82);
        if (mat == 6.) {
            // Recessed diffuser ribs remain visible close to the fixture.
            emit = vec3(.76,.95,1.) * (.77 + .23 * smoothstep(.07,.14,abs(fract(uv.x * 14.)-.5)));
        }
        if (mat == 7.) emit = vec3(.95,.13,.015);
    }
    float spec = 0.5 * pow(ndl, 50.) / (0.1 + ndl);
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
    if (eye.w > .5) {
        vec3 fixtureLight = vec3(0.);
        vec3 scatter = vec3(0.);
        for (int i = 0; i < 12; ++i) {
            vec4 lamp = fixtures[i];
            if (lamp.w <= 0.) continue;
            vec3 intensity = fixtureColors[i].rgb * lamp.w / 39.4784;
            vec3 toLamp = lamp.xyz - P;
            float r2 = dot(toLamp, toLamp);
            if (r2 < 49.) {
                vec3 L = toLamp * inversesqrt(max(.0001, r2));
                vec3 H = normalize(L - dir);
                float incidence = max(0., dot(-n, L));
                float gloss = mat == 4. ? 48. : 17.;
                float highlight = pow(max(0., dot(-n, H)), gloss) * (gloss + 2.) * .012;
                float falloff = (1. - smoothstep(25., 49., r2)) / (.5 + r2);
                fixtureLight += (wall + highlight) * (incidence * falloff * intensity);
            }
            if (eye.w > 1.5) {
                // Length of the visible camera ray inside a small pool of haze.
                vec3 offset = lamp.xyz - eye.xyz;
                float t = dot(offset, dir);
                vec3 perp = offset - t * dir;
                float chord = sqrt(max(0., 6.25 - dot(perp, perp)));
                float visible = max(0., min(d, t + chord) - max(0., t - chord));
                scatter += visible * chord * chord * intensity * .0025;
            }
        }
        c += fixtureLight + scatter;
    }
    if (mat == 3.)
        c = clamp(vec3(.23301275, .103867, .05822) +
                      dot(texture2D(surface, uv).rgb, vec3(.35, .45, .2)) *
                          (2. * linearize(vec3(.651535, .684915, .0409534)) - 1.),
                  0., 1.);
    float horizon = 1. - smoothstep(80., 99., dot(ray, light.yzw));
    gl_FragColor = vec4(displayColor(max(vec3(0.), c * horizon)), 1.);
}
