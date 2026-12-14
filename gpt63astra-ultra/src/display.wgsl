// Linear HDR bloom with a pyramid of progressively wider tent filters.
struct Camera {
    eye: vec4f, forward: vec4f, right: vec4f, up: vec4f,
    frame: vec4u, lens: vec4f,
}
struct Vertex {
    @builtin(position) pos: vec4f,
    @location(0) uv: vec2f,
}
@group(0) @binding(0) var source: texture_2d<f32>;
@group(0) @binding(1) var linear_sampler: sampler;
@group(0) @binding(2) var secondary: texture_2d<f32>;
@group(0) @binding(3) var<uniform> camera: Camera;

@vertex fn screen(@builtin(vertex_index) i: u32) -> Vertex {
    let v = vec2f(f32(i << 1u & 2u), f32(i & 2u));
    return Vertex(vec4f(v * 2. - 1., 0., 1.), vec2f(v.x, 1.-v.y));
}
fn tap(uv:vec2f) -> vec3f {
    return textureSampleLevel(source, linear_sampler, uv, 0.).rgb;
}
// Cross-bilateral reconstruction. The support shrinks as the estimate
// converges. At depth discontinuities only pixels on the same surface vote.
@fragment fn reconstruct(v:Vertex) -> @location(0) vec4f {
    let center = textureSampleLevel(source,linear_sampler,v.uv,0.);
    let pixel = vec2i(v.pos.xy);
    let g = textureLoad(secondary,pixel,0);
    let spp = f32(camera.frame.z+1u);
    let peak = max(max(center.r,center.g),center.b);
    if camera.frame.w>1u || center.w>=420. || peak>1.5 || spp>=1024. {
        return vec4f(center.rgb,1.);
    }
    let error = g.w/spp;
    let base = 0.000035+dot(center.rgb,center.rgb)*0.065;
    let prior = base*5. / spp;
    let radius = select(1,2,spp<20.);
    var total = center.rgb;
    var weight = 1.;
    let hi = vec2i(textureDimensions(source))-1;
    for(var y=-radius; y<=radius; y++) {
        for(var x=-radius; x<=radius; x++) {
            if x==0 && y==0 {continue;}
            let point = clamp(pixel+vec2i(x,y),vec2i(0),hi);
            let tap4 = textureLoad(source,point,0);
            let guide = textureLoad(secondary,point,0);
            let shape = smoothstep(0.82,0.985,dot(guide.xyz,g.xyz));
            let dz = (center.w-tap4.w)/(0.003+0.016*center.w);
            let diff = center.rgb-tap4.rgb;
            let sigma2 = prior + 1.65*(min(error,base*1.6)+min(guide.w/spp,base*1.6));
            let delta = dot(diff,diff)/sigma2;
            let k = shape*exp2(-0.49*f32(x*x+y*y) - dz*dz - 0.54*delta);
            total += tap4.rgb*k;
            weight += k;
        }
    }
    let amount = clamp((prior+error)/(0.09*base+prior+error),0.,1.);
    return vec4f(mix(center.rgb,total/weight,amount),1.);
}
@fragment fn reduce(v:Vertex) -> @location(0) vec4f {
    let uv = v.uv;
    let d = 0.6/vec2f(textureDimensions(source));
    let r = vec2f(d.x,-d.y);
    return vec4f((tap(uv+d)+tap(uv-d)+tap(uv+r)+tap(uv-r))*0.25,1.);
}
@fragment fn expand(v:Vertex) -> @location(0) vec4f {
    let d = 1./vec2f(textureDimensions(source));
    let r = vec2f(d.x,0.);
    let u = vec2f(0.,d.y);
    let uv = v.uv;
    let c = 4.*tap(uv) + 2.*(tap(uv+r)+tap(uv-r)+tap(uv+u)+tap(uv-u))
          + tap(uv+r+u)+tap(uv-r-u)+tap(uv+r-u)+tap(uv-r+u);
    return vec4f((0.89/16.)*c,0.);
}

fn film(v:Vertex) -> vec3f {
    let lens = textureSampleLevel(secondary,linear_sampler,v.uv,0.).rgb;
    let d = v.uv-0.5;
    let vignette = 1.-0.68*dot(d,d);
    let rgb = (tap(v.uv)*0.86 + lens*0.036)*exp2(camera.right.w)*vignette;
    let x = max(rgb-0.0018,vec3f(0.));
    let roll = x*(1.55*x+0.20)/(x*(1.54*x+0.84)+0.255);
    let grain = fract(52.982 * fract(dot(v.pos.xy,vec2f(0.06711056,0.00583715))))-0.5;
    return clamp(roll + 0.009*grain*sqrt(roll),vec3f(0.),vec3f(1.));
}
@fragment fn grade(v:Vertex) -> @location(0) vec4f {
    return vec4f(film(v),1.);
}
@fragment fn encode(v:Vertex) -> @location(0) vec4f {
    let c = film(v);
    return vec4f(select(12.92*c,1.055*pow(c,vec3f(1./2.4))-0.055,c>vec3f(0.0031308)),1.);
}
