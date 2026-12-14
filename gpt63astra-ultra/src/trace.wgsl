// One primary sample per pixel per dispatch. Distances are in metres.
// The same integrator runs on any Vulkan compute device, without RT extensions.
struct Camera {
    eye: vec4f, forward: vec4f, right: vec4f, up: vec4f,
    frame: vec4u, lens: vec4f,
}
struct Node { lo: vec3f, first: u32, hi: vec3f, count: u32 }
struct Triangle { a: vec3f, material: u32, e1: vec3f, pad: f32, e2: vec3f, pad2: f32 }
struct Light { a: vec3f, power: f32, b: vec3f, pad: f32, rgb: vec3f, pad2: f32 }
struct Hit { t: f32, id: u32 }
struct Surface {
    color: vec3f, normal: vec3f, rough: f32, metal: f32, wet: f32, emission: vec3f,
}
@group(0) @binding(0) var<uniform> camera: Camera;
@group(0) @binding(1) var<storage,read> nodes: array<Node>;
@group(0) @binding(2) var<storage,read> faces: array<Triangle>;
@group(0) @binding(3) var<storage,read> lights: array<Light>;
@group(0) @binding(4) var<storage,read_write> mean: array<vec4f>;
@group(0) @binding(5) var output: texture_storage_2d<rgba16float,write>;
@group(0) @binding(6) var fields: texture_2d<f32>;
@group(0) @binding(7) var repeat_linear: sampler;

@group(0) @binding(8) var guides: texture_storage_2d<rgba16float,write>;
var<private> depth: f32;
var<private> geometry: vec3f;

const PI = 3.14159265;
const NONE = 0xffffffffu;
const FLOOR = 0xfffffffeu;
const FAR = 420.;
const EPS = 0.00055;
var<private> state: u32;

fn hash(x:u32) -> u32 {
    var v = x * 747796405u + 2891336453u;
    v = ((v >> ((v >> 28u) + 4u)) ^ v) * 277803737u;
    return (v >> 22u) ^ v;
}
fn rnd() -> f32 {
    state = hash(state);
    return f32(state >> 8u)*(1./16777216.);
}
fn sq(x:f32) -> f32 {return x*x;}
fn sat(x:f32) -> f32 {return clamp(x,0.,1.);}
fn pow5(x:f32) -> f32 {let t=x*x; return t*t*x;}
fn disk(x:vec2f) -> vec2f {let a = x.x*2.*PI; return sqrt(x.y)*vec2f(cos(a),sin(a));}
fn tangent(n:vec3f) -> vec3f {
    return normalize(cross(n,select(vec3f(0.,1.,0.),vec3f(1.,0.,0.),abs(n.y)>0.88)));
}
fn around(n:vec3f, d:vec2f, y:f32) -> vec3f {
    let x = tangent(n);
    return normalize(d.x*x+y*n+d.y*cross(x,n));
}

// Slab test. Only children which can beat the current closest hit are pushed.
fn entry(i:u32, o:vec3f, inv:vec3f, limit:f32) -> f32 {
    let a = (nodes[i].lo-o)*inv;
    let b = (nodes[i].hi-o)*inv;
    let low = min(a,b);
    let high = max(a,b);
    let t0 = max(max(low.x,low.y),max(low.z,EPS));
    let t1 = min(min(high.x,high.y),min(high.z,limit));
    return select(FAR+1.,t0,t0<=t1);
}

fn intersect(o:vec3f, d:vec3f, limit:f32, shadow:bool) -> Hit {
    var hit = Hit(limit,NONE);
    if d.y < -1e-7 && o.y>0. {
        let t = -o.y/d.y;
        if t < limit {hit = Hit(t,FLOOR);}
    }
    let inv = 1./select(d,vec3f(1e-12),abs(d)<vec3f(1e-12));
    var stack: array<u32,48>;
    var count = 0u;
    var idx = 0u;
    loop {
        let node = nodes[idx];
        if node.count == 0u {
            let a = node.first;
            let b = a+1u;
            let ta = entry(a,o,inv,hit.t);
            let tb = entry(b,o,inv,hit.t);
            if min(ta,tb) <= hit.t {
                if max(ta,tb) <= hit.t {
                    stack[count] = select(a,b,ta<tb);
                    count++;
                }
                idx = select(b,a,ta<tb);
                continue;
            }
        } else {
            for(var i=node.first; i<node.first+node.count; i++) {
                let tri = faces[i];
                let p = cross(d,tri.e2);
                let det = dot(tri.e1,p);
                if abs(det) < 1e-10 { continue; }
                let s = o-tri.a;
                let idet = 1./det;
                let u = dot(s,p)*idet;
                if u<0. || u>1. { continue; }
                let q = cross(s,tri.e1);
                let v = dot(d,q)*idet;
                let t = dot(tri.e2,q)*idet;
                if v>=0. && u+v<=1. && t>EPS && t<hit.t {
                    hit = Hit(t,i);
                    if shadow {return hit;}
                }
            }
        }
        if count==0u {break;}
        count--;
        idx = stack[count];
    }
    return hit;
}

fn noise(p:vec2f) -> vec4f {
    return textureSampleLevel(fields,repeat_linear,p*(1./512.),0.);
}
fn fbm(p:vec2f) -> f32 {
    return 0.51*noise(p).x + 0.27*noise(p.yx*2.08).z + 0.145*noise(p*4.28).y + 0.075*noise(p.yx*9.34).w;
}

// Warp a Voronoi tessellation to break up mud clods at the waterline.
// The gap between nearest and second nearest cells forms the fissures.
fn soil(uv: vec2f) -> vec4f {
    let q = uv*vec2f(11.,9.) + (noise(uv*8.).xy-0.5)*0.82;
    let base = floor(q);
    let st = fract(q);
    var a = 9.;
    var b = 9.;
    var center = vec2f(0.);
    var tint = 0.;
    for(var i=-1; i<=1; i++) {
        for(var j=-1; j<=1; j++) {
            let cell = vec2f(f32(i),f32(j));
            let jitter = noise(base + cell + 0.5);
            let d = st - cell - jitter.xy*0.86 - 0.07;
            let d2 = dot(d,d);
            if d2<a {
                b=a; a=d2; center=d; tint=jitter.z;
            } else {b=min(b,d2);}
        }
    }
    let crack = 1.-smoothstep(0.005,0.091,sqrt(b)-sqrt(a));
    return vec4f(center*(0.2+0.32*crack),tint,crack);
}

// Base reflectance (linear) and roughness. IDs match scene::mat.
const PALETTE = array<vec4f,27>(
    vec4f(0.28,0.28,0.25,0.77),vec4f(0.105,0.112,0.105,0.79),
    vec4f(0.072,0.407,0.337,0.51),vec4f(0.43,0.47,0.43,0.55),
    vec4f(0.033,0.213,0.204,0.47),vec4f(0.11,0.134,0.141,0.45),
    vec4f(0.048,0.055,0.064,0.53),vec4f(0.22,0.084,0.037,0.78),
    vec4f(0.39,0.411,0.426,0.36),vec4f(0.73,0.728,0.71,0.132),
    vec4f(0.134,0.092,0.063,0.76),vec4f(0.023,0.026,0.028,0.72),
    vec4f(0.018,0.038,0.044,0.115),vec4f(0.71,0.39,0.08,0.55),
    vec4f(0.345,0.061,0.027,0.55),vec4f(0.073,0.093,0.045,0.92),
    vec4f(0.152,0.135,0.065,0.81),vec4f(0.183,0.167,0.15,0.83),
    vec4f(0.058,0.065,0.064,0.81),vec4f(0.67,0.65,0.54,0.6),
    vec4f(58.,2.15,12.2,0.),vec4f(2.4,11.,15.,0.),
    vec4f(8.,2.25,0.44,0.),vec4f(0.54,0.25,0.089,0.),
    vec4f(0.16,0.48,0.58,0.),vec4f(12.,0.14,0.022,0.),
    vec4f(0.097,0.091,0.079,0.82)
);

fn material(p:vec3f,n:vec3f,m:u32) -> Surface {
    let data = PALETTE[m];
    if m>=20u && m<26u {
        return Surface(vec3f(0.),n,0.6,0.,0.,data.rgb);
    }
    let axis = abs(n);
    let vertical = axis.y < max(axis.x,axis.z);
    let uv = select(p.xz,vec2f(select(p.x,p.z,axis.x>axis.z),p.y),vertical);
    let broad = fbm(uv*0.62);
    let flake = noise(uv*28.5);
    let grain = noise(uv*128.);
    let dirt = fbm(uv*4.3);
    var age = broad*0.49+dirt*0.29+0.12*flake.x+0.1*grain.x;
    var albedo = data.rgb;
    var roughness = data.a;
    var metal = 0.;
    var wet = 0.;
    var bump = (flake.yz+grain.wy-1.)*0.12;
    if m==26u {
        // Thin films over porous ballast and mud. A broad water table cuts
        // through a warped, multi-frequency relief field to form puddle edges.
        let warp = noise(uv*1.85).yz - 0.5;
        let level = fbm(uv*vec2f(0.47,0.69)+0.23*warp)*0.63+0.23*dirt+0.09*flake.x+0.05*grain.z;
        let clods = soil(uv);
        let water = 1.-smoothstep(0.444,0.492,level+0.042*(clods.z-0.5)-0.02*clods.w);
        let grit = smoothstep(0.52,0.82,flake.x*0.52+grain.y*0.48);
        albedo = mix(albedo,vec3f(0.28,0.285,0.25),grit);
        albedo *= mix((0.5+0.6*clods.z)*(1.-0.68*clods.w),0.19,water);
        albedo *= mix(vec3f(0.72,0.93,0.95),vec3f(1.03,0.99,0.81),smoothstep(0.27,0.73,broad));
        wet = 0.37 + 0.63*water;
        roughness = mix(0.63,0.079,water);
        let corrugation = noise(uv*vec2f(9.8,28.)+warp*0.55);
        let ripples = (corrugation.xy-0.5)*vec2f(0.023,0.041)+(grain.yz-0.5)*0.007;
        bump = mix(bump*2.25+0.13*warp+clods.xy,ripples,water);
        age += (grain.x-0.5)*0.43;
    } else {
        if m==5u || m==6u || m==8u || m==9u {metal=0.76;}
        if m==10u {
            let fibres = noise(uv*vec2f(4.,116.)+0.54*flake.x).z;
            age += 0.48*(fibres-0.5);
            bump *= vec2f(0.45,1.5);
        }
        if vertical && m!=12u {
            let streaks = noise(uv*vec2f(4.5,0.56)+vec2f(0.066*dirt,0.)).xy;
            let runoff = fbm(uv*vec2f(14.,0.46)+vec2f(0.10*dirt,0.))*0.73+0.27*streaks.y;
            let streak = smoothstep(0.475,0.714,runoff*0.87+0.13*broad);
            albedo *= 1.-0.83*streak;
            age += 0.52*(runoff-0.5);
            if m>=2u && m<=8u {
                let decay = runoff*0.34+0.21*flake.x+dirt*0.29+grain.x*0.16;
                let ox = smoothstep(0.645,0.714,decay);
                let chips = smoothstep(0.59,0.72,decay)*smoothstep(0.32,0.6,grain.y);
                bump += chips*(grain.xz-0.5)*0.74;
                albedo *= 1.-chips*0.7;
                albedo = mix(albedo,vec3f(0.203,0.069,0.025),ox);
                metal *= 1.-ox;
                roughness += 0.21*ox;
            }
        }
        if n.y>0.65 && m!=16u {
            wet = 0.34+0.48*smoothstep(0.35,0.77,age);
            roughness *= 1.-0.59*wet;
            albedo *= 1.-0.36*wet;
            bump *= 1.-0.49*wet;
        }
        if m==0u && n.y>0.95 {
            // Water gathers between expansion joints in the platform slabs.
            let slab = uv/vec2f(1.34,1.6);
            let edges = (0.5-abs(fract(slab)-0.5))*vec2f(1.34,1.6);
            let seam = 1.-smoothstep(0.003,0.011,min(edges.x,edges.y)+0.006*(grain.x-0.5));
            let patina = noise(floor(slab)+0.5).xy;
            let film = 1.-smoothstep(0.45,0.581,age+0.12*(patina.x-0.5));
            albedo *= (0.76+0.31*patina.y)*(1.-0.55*film)*(1.-0.83*seam);
            wet = 0.43+0.56*film;
            roughness = mix(0.51,0.098,film)+0.22*seam;
            bump *= 0.9-0.77*film;
        }
        if m==9u || m==12u {
            bump *= 0.093;
            metal = select(0.,0.97,m==9u);
            wet = 1.;
        }
    }
    let t = tangent(n);
    let perturbed = normalize(n+t*bump.x+cross(n,t)*bump.y);
    albedo *= clamp(0.88 + 1.8*(age-0.5) + 0.34*(grain.z-0.5), 0.14, 1.65);
    return Surface(albedo,perturbed,clamp(roughness+(dirt-0.5)*0.13,0.045,0.95),metal,wet,vec3f(0.));
}

fn sky(d:vec3f) -> vec3f {
    let uv = d.xz/(abs(d.y)+0.16);
    let cloud = fbm(uv*2.7+16.9)*0.55+fbm(uv*0.77)*0.45;
    let grad = smoothstep(-0.2,0.64,d.y);
    let horizon = vec3f(0.037,0.133,0.187);
    let vault = vec3f(0.159,0.479,0.678);
    let backlight = pow5(max(0.,dot(d,normalize(vec3f(0.51,0.58,-0.77)))));
    return mix(horizon,vault,grad)*(0.81+0.37*cloud)*(0.94+0.21*backlight);
}

fn haze(o:vec3f,d:vec3f,t:f32,primary:bool) -> f32 {
    // Layered mist fades above the roofs. Integrate along the path rather
    // than sampling only the endpoint, to keep depth transitions continuous.
    let steps = select(2u,8u,primary);
    var density = 0.;
    for(var i=0u;i<steps;i++) {
        let p = o + d*(t*(f32(i)+0.5)/f32(steps));
        let height = exp(-0.049*max(p.y-1.,0.));
        let mist = fbm(p.xz*0.054+p.y*vec2f(0.072,0.14));
        density += height*(0.36+1.23*mist);
    }
    return exp(-camera.eye.w*density/f32(steps)*(0.0043+0.00047*t)*t);
}

fn airlight(o:vec3f,d:vec3f,t:f32,preview:bool) -> vec3f {
    // Equiangular importance sampling integrates single scattering around a
    // finite line emitter. Each sample checks visibility back to the light.
    var energy = vec3f(0.);
    if camera.eye.w==0. {return energy;}
    for(var i=0u;i<arrayLength(&lights);i++) {
        let l = lights[i];
        let pos = mix(l.a,l.b,select(rnd(),0.5,preview));
        let v = pos-o;
        let z = dot(v,d);
        if z < -3. || z>t+4. {continue;}
        let delta = v-d*z;
        let r2 = dot(delta,delta);
        if r2>48. {continue;}
        let r = sqrt(r2+0.115);
        let a = atan(-z/r);
        let b = atan((t-z)/r);
        let along = clamp(z+r*tan(mix(a,b,rnd())),0.,t);
        let to_light = pos-(o+d*along);
        let dist = max(0.001,length(to_light));
        var visibility = 1.;
        if !preview && intersect(o+d*along,to_light/dist,dist-EPS,true).id!=NONE {
            visibility = 0.13;
        }
        let attenuation = exp(-0.79*dist-0.017*along);
        let phase = 1.+0.29*dot(d,to_light/dist);
        energy += l.rgb*(l.power*(b-a)*attenuation*phase*visibility/(r+0.19));
    }
    return energy * (camera.eye.w*0.015);
}

fn fresnel(f0:vec3f, cosine:f32) -> vec3f {
    return f0+(1.-f0)*pow5(1.-sat(cosine));
}

// Lambert + GGX / Smith, sampling a finite strip at a random point. An
// independent shadow ray to each nearby source preserves narrow penumbras.
fn direct(p:vec3f,ng:vec3f,v:vec3f,s:Surface,f0:vec3f) -> vec3f {
    let n = s.normal;
    let diffuse = s.color*(1.-s.metal)/PI;
    let nv = max(dot(n,v),0.025);
    let a = max(sq(s.rough),0.059);
    let a2 = a*a;
    let k = a*0.5;
    let gv = nv*(1.-k)+k;
    var sum = vec3f(0.);
    for(var i=0u;i<arrayLength(&lights);i++) {
        let lamp = lights[i];
        let delta = mix(lamp.a,lamp.b,rnd())-p;
        let d2 = dot(delta,delta);
        if d2>196. || dot(delta,ng)<0. {continue;}
        let dist = sqrt(d2);
        let l = delta/dist;
        let nl = dot(n,l);
        if nl<=0. {continue;}
        let h = normalize(l+v);
        let nh = sat(dot(n,h));
        let distribution = a2 / (PI*sq(1.+(a2-1.)*nh*nh));
        let visibility = 0.25/(gv*(nl*(1.-k)+k));
        let spec = fresnel(f0,dot(h,v))*distribution*visibility;
        let incoming = lamp.rgb*(2.65*lamp.power*nl*(1.-smoothstep(84.,196.,d2))/(d2+0.26));
        if intersect(p,l,dist-EPS,true).id == NONE {
            sum += incoming*(diffuse+min(spec,vec3f(2.)));
        }
    }
    return sum;
}

fn integrate(origin:vec3f, direction:vec3f, preview:bool) -> vec3f {
    var o = origin;
    var d = direction;
    var result = vec3f(0.);
    var indirect = vec3f(0.);
    var specular = vec3f(0.);
    var glossy = vec3f(0.);
    var pivot = vec3f(0.);
    var reflected_peak = 1.;
    // Branch 0 is the eye ray. Branches 1 and 2 collect diffuse and glossy
    // incident radiance, including direct neon lighting at the second vertex.
    for(var branch=0u; branch<3u; branch++) {
        if branch==2u {
            if max(max(specular.r,specular.g),specular.b)<0.006 {break;}
            d = glossy;
            o = pivot;
        }
        let throughput = select(select(vec3f(1.),indirect,branch==1u),specular,branch==2u);
        let hit = intersect(o,d,FAR,false);
        if branch==0u {depth=hit.t; result += airlight(o,d,hit.t,preview);}
        if hit.id==NONE {
            result += throughput*sky(d);
            if branch==0u {break;}
            continue;
        }
        var m = 26u;
        var ng = vec3f(0.,1.,0.);
        if hit.id!=FLOOR {
            let face = faces[hit.id];
            ng = normalize(cross(face.e1,face.e2));
            ng = select(ng,-ng,dot(ng,d)>0.);
            m = face.material;
        }
        if branch==0u {geometry=ng;}
        let p = o+d*hit.t;
        let s = material(p,ng,m);
        let trans = haze(o,d,hit.t,branch==0u);
        let fog_color = mix(vec3f(0.016,0.041,0.051),sky(d),smoothstep(10.,79.,hit.t));
        result += throughput * (1.-trans)*fog_color;
        if any(s.emission>vec3f(0.)) {
            if branch==0u {result += trans*s.emission;}
            // Broad lobes are already sampled explicitly by direct(). Only
            // sharp reflections need a bright image of the actual filament.
            if branch==2u {
                let peak = max(max(s.emission.x,s.emission.y),s.emission.z);
                result += throughput*trans*s.emission*min(1.,reflected_peak/peak);
            }
            if branch==0u {break;}
            continue;
        }
        let start = p + ng*EPS*1.65;
        let nv = sat(-dot(s.normal,d));
        let f0 = mix(vec3f(0.037),s.color,s.metal);
        let albedo = s.color*(1.-s.metal);
        var lighting = direct(start,ng,-d,s,f0);
        if branch>0u {lighting = min(lighting,vec3f(1.42));}
        let ambient = vec3f(0.067,0.164,0.178)*(0.62+0.38*s.normal.y);
        let reflectance = fresnel(f0,nv)*(1.-s.rough*0.67);
        if branch>0u || preview {
            lighting += ambient*(albedo+reflectance);
        } else {
            lighting += ambient*albedo*0.14;
        }
        result += throughput*trans*lighting;
        if preview {break;}
        if branch>0u {continue;}
        pivot = start;
        indirect = trans*albedo*(1.-reflectance)*0.69;
        reflected_peak = mix(8.,0.125,smoothstep(0.068,0.33,s.rough));
        specular = trans*reflectance*mix(0.3,0.85,max(s.wet,s.metal));
        let xi = vec2f(rnd(),rnd());
        let phi = 2.*PI*xi.x;
        let r = sq(s.rough)*sqrt(xi.y/max(1.-xi.y,0.00001));
        let h = around(s.normal,r*vec2f(cos(phi),sin(phi)),1.);
        glossy = reflect(d,h);
        if dot(glossy,ng)<0. {specular=vec3f(0.);}
        let u = vec2f(rnd(),rnd());
        d = around(s.normal,disk(u),sqrt(1.-u.y));
        if dot(d,ng)<0. {d = reflect(d,ng);}
        o = pivot;
    }
    return result;
}

@compute @workgroup_size(8,8)
fn trace(@builtin(global_invocation_id) id:vec3u) {
    let frame = camera.frame;
    let step = frame.w;
    let pixel = id.xy*step;
    if any(pixel>=frame.xy) {return;}
    let index = pixel.y*frame.x+pixel.x;
    state = hash(index+hash(frame.z));
    let jitter = fract(vec2f(f32(hash(index)),f32(hash(index+37211u)))*(1./4294967296.)
        + f32(frame.z)*vec2f(0.75487766,0.5698403));
    let center = vec2f(pixel)+select(jitter,vec2f(0.5),step>1u)*f32(step);
    let uv = (2.*center-vec2f(frame.xy))/f32(frame.y);
    let f = camera.forward;
    let ray = f.xyz + (uv.x*camera.right.xyz-uv.y*camera.up.xyz)*f.w;
    let lens = disk(vec2f(rnd(),rnd()))*camera.lens.x;
    let offset = camera.right.xyz*lens.x+camera.up.xyz*lens.y;
    let d = normalize(ray-offset/camera.up.w);
    var c = integrate(camera.eye.xyz+offset,d,step>1u);
    c = clamp(c,vec3f(0.),vec3f(60.));
    // Accumulate the second moment alongside radiance to estimate the local
    // sampling error. Filtered results never feed back into this history.
    var moments = vec4f(c,dot(c,c));
    if step==1u {
        if frame.z!=0u {moments = mix(mean[index],moments,1./f32(frame.z+1u));}
        mean[index] = moments;
    }
    let variance = max(0.,moments.w - dot(moments.rgb,moments.rgb));
    for(var y=0u;y<step;y++) {
        for(var x=0u;x<step;x++) {
            let dst = pixel+vec2u(x,y);
            if all(dst<frame.xy) {
                textureStore(output,vec2i(dst),vec4f(moments.rgb,depth));
                textureStore(guides,vec2i(dst),vec4f(geometry,variance));
            }
        }
    }
}
