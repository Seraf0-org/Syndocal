// Y-up, right handed world. Draw the reflected geometry below the water
// plane in the same pass. All illumination is accumulated in linear HDR.
struct View {
    eye: vec4f, right: vec4f, up: vec4f, forward: vec4f,
    // width, height, seconds, haze
    frame: vec4f,
    // city, water level, scene scale, encode gamma
    env: vec4f,
}
@group(0) @binding(0) var<uniform> cam: View;
@group(0) @binding(1) var depth: texture_depth_2d;
@group(0) @binding(2) var hdr: texture_2d<f32>;
@group(0) @binding(3) var filter_sampler: sampler;
@group(0) @binding(4) var direct: texture_2d<f32>;
@group(0) @binding(5) var volume: texture_2d<f32>;
@group(0) @binding(6) var reflection: texture_2d<f32>;
const NEAR = 0.035;
const SUN = vec3f(-0.19,0.18,-0.965);

fn view(p: vec3f) -> vec3f {
    let v = p-cam.eye.xyz;
    return vec3f(dot(v,cam.right.xyz)/cam.right.w,dot(v,cam.up.xyz)/cam.up.w,dot(v,cam.forward.xyz));
}
fn ray(uv: vec2f) -> vec3f {
    let xy=(uv-0.5)*vec2f(2,-2);
    return cam.forward.xyz + cam.right.xyz*cam.right.w*xy.x + cam.up.xyz*cam.up.w*xy.y;
}
fn mirror(p:vec3f) -> vec3f { return vec3f(p.x,2.*cam.env.y-p.y,p.z); }
fn hash(p:vec2f) -> f32 {
    let q=fract(vec3f(p.xyx)*vec3f(0.1031,0.103,0.0973));
    let v=q+dot(q,q.yzx+33.33);
    return fract((v.x+v.y)*v.z);
}
fn noise(p:vec2f)->f32 {
    let i=floor(p); let f=fract(p); let u=f*f*(3.-2.*f);
    return mix(mix(hash(i),hash(i+vec2f(1,0)),u.x),
               mix(hash(i+vec2f(0,1)),hash(i+1.),u.x),u.y);
}

struct Solid {
    @builtin(position) clip:vec4f,
    @location(0) pos:vec3f,
    @location(1) normal:vec3f,
    @location(2) color:vec4f,
    @location(3) reflected:f32,
}
@vertex fn solid_vs(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) c:vec4f,
                    @builtin(instance_index) i:u32) -> Solid {
    let q=view(select(p,mirror(p),i==1u));
    return Solid(vec4f(q.xy,q.z-NEAR,q.z),p,n,c,f32(i));
}
@fragment fn solid_fs(v:Solid) -> @location(0) vec4f {
    let n=v.normal;
    let p=v.pos;
    let grid=abs(fract(p.xz-0.5)-0.5)/max(fwidth(p.xz),vec2f(0.0001));
    let back=max(dot(n,SUN),0.);
    let moon=max(dot(n,normalize(vec3f(0.4,0.68,0.28))),0.);
    let warm=vec3f(1.0,0.46,0.20)*cam.env.x;
    let eye=normalize(cam.eye.xyz-p);
    var albedo=v.color.rgb;
    if (v.color.w==1.0 && n.y>0.9) {
        albedo+=vec3f(0.095,0.115,0.14)*(1.-smoothstep(0.18,0.94,min(grid.x,grid.y)));
    }
    var col=albedo*(vec3f(0.11,0.14,0.21)*(0.34+moon*1.45)+warm*back*1.25);
    col+=pow(max(dot(reflect(-SUN,n),eye),0.),40.)*warm*0.36;
    if (v.color.w==2.0 && abs(n.y)<0.1) {
        let st=vec2f(p.x+p.z,p.y)*vec2f(36.,29.)/cam.env.z;
        let id=hash(floor(st)); let pane=fract(st);
        let window=pane.x>0.16 && pane.x<0.85 && pane.y>0.23 && pane.y<0.84;
        if window {
            col*=0.28+id*0.6;
            if (id>0.92) {col+=vec3f(1.23,0.52,0.19)*(id-0.92)*9.;}
        }
    }
    if v.color.w==3. {col=albedo;}
    if cam.env.x>0.5 {
        let d=distance(cam.eye.xyz,p)/cam.env.z;
        let haze=vec3f(0.46,0.27,0.26)+vec3f(0.35,0.11,0.035)*pow(max(dot(-eye,SUN),0.),6.);
        col=mix(col,haze,1.-exp(-max(d-1.6,0.)*0.098));
    }
    if v.reflected>0.5 && p.y<cam.env.y { discard; }
    return vec4f(col,1.);
}

// The projected beam occupies a narrow oriented quad. Raster cost depends
// on projected width instead of a full-screen pass per fixture.
struct Light {
    @builtin(position) clip:vec4f,
    @location(0) @interpolate(flat) start:vec4f,
    @location(1) @interpolate(flat) axis:vec4f,
    @location(2) @interpolate(flat) light:vec4f,
    @location(3) @interpolate(flat) reflected:f32,
}
@vertex fn beam_vs(@builtin(vertex_index) i:u32,@location(0) origin:vec4f,
                   @location(1) axis:vec4f,@location(2) light:vec4f) -> Light {
    let reflected=i>=6u && i<12u;
    let src=select(origin.xyz,mirror(origin.xyz),reflected);
    let dir=axis.xyz*vec3f(1,select(1.,-1.,reflected),1);
    let a=view(src);
    let b=view(src+axis.w*dir);
    let corners=array<vec2f,6>(vec2f(0,-1),vec2f(1,-1),vec2f(0,1),vec2f(0,1),vec2f(1,-1),vec2f(1,1));
    let corner=corners[i%6u];
    var pos=vec2f(-2.);
    if a.z>0.3 && b.z>light.w+0.1 {
        let p=a.xy/a.z; let q=b.xy/b.z;
        let along=normalize(q-p+vec2f(1e-7));
        let normal=vec2f(-along.y,along.x);
        let radius=max(0.34,light.w);
        let pad=radius*(1./min(cam.up.w,cam.right.w)+max(length(p),length(q)))/max(0.05,min(a.z,b.z)-radius)
            +18./min(cam.frame.x,cam.frame.y);
        pos=mix(p,q,corner.x)+pad*(along*(corner.x*2.-1.)+normal*corner.y);
    } else if max(a.z,b.z)+light.w>0. {
        pos=vec2f(corner.x*2.-1.,corner.y);
    }
    return Light(vec4f(pos,0.,1.),vec4f(src,origin.w),vec4f(dir,axis.w),light,select(f32(reflected),-1.,i>=12u));
}

@fragment fn beam_fs(v:Light) -> @location(0) vec4f {
    let reduced=v.reflected<0. || (v.reflected>0. && cam.eye.w>0.);
    let uv=v.clip.xy/select(cam.frame.xy,ceil(cam.frame.xy*0.5),reduced);
    let line=ray(uv);
    let dir=normalize(line);
    let z=textureLoad(depth,vec2i(uv*cam.frame.xy),0);
    let surfaceDist=NEAR*length(line)/max(1.-z,1e-7);
    let rel=v.start.xyz-cam.eye.xyz;
    let forward=v.axis.xyz;
    let extent=v.axis.w;
    let laser=v.start.w<0.;
    let projection=dot(dir,forward);
    let srcDist=dot(rel,dir);
    let cross2=max(1.-projection*projection,1e-6);
    // Clip the ray to both end planes, the opaque depth and the water.
    // Integrating a narrow cross section analytically avoids step artifacts
    // and keeps the laser core visible when narrower than a pixel.
    let dd=select(projection,1e-6,abs(projection)<1e-6);
    let ends=(dot(rel,forward)+vec2f(0.,extent))/dd;
    let plane=(cam.eye.y-cam.env.y)/max(1e-7,-dir.y);
    if v.reflected>0. && plane>surfaceDist {discard;}
    let front=select(0.,plane,v.reflected>0.5);
    let deck=(cam.eye.y+0.005)/max(1e-7,-dir.y);
    let limit=select(min(surfaceDist,deck),surfaceDist,v.reflected>0.5);
    let lo=max(front,min(ends.x,ends.y));
    let hi=min(limit,max(ends.x,ends.y));
    let closest=(srcDist-projection*dot(rel,forward))/cross2;
    let sampleDist=clamp(mix(clamp(closest,lo,max(lo,hi)),(lo+hi)*0.5,1.-smoothstep(0.,0.028,cross2)),0.,limit);
    let hit=dir*sampleDist-rel;
    let t=clamp(dot(hit,forward),0.,extent);
    let pixel=max(0.00001,cam.up.w*select(2.,4.,reduced)*sampleDist/cam.frame.y);
    let radius=max(mix(abs(v.start.w),v.light.w,t/extent),pixel*0.72);
    let h=length(hit-forward*t)/radius;
    let chord=radius*inverseSqrt(cross2+0.002);
    let edge=(1.-smoothstep(0.83,1.,t/extent))*smoothstep(0.,chord,max(0.,hi-lo));
    let path=min(2.1,inverseSqrt(cross2+0.05));
    let falloff=1./(1.+0.11*t+0.28*radius);
    let mist=exp(-2.1*h*h)+0.11*exp(-0.62*h*h)+0.23*(1.-smoothstep(0.48,0.84,h));
    let core=3.6*exp(-0.94*h*h)+0.13*exp(-0.046*h*h);
    var energy=select(0.72*mist,core,laser)*edge*path*falloff*cam.frame.w;
    // A soft footprint at the actual depth-buffer intersection.
    let surface=dir*surfaceDist-rel;
    let reach=dot(surface,forward);
    if reach>0.04 && reach<extent && surfaceDist>=front && surfaceDist<=limit {
        let spotRadius=max(mix(abs(v.start.w),v.light.w,reach/extent),pixel);
        let radial=length(surface-forward*reach)/spotRadius;
        energy+=select(1.65,5.0,laser)*exp(-1.82*radial*radial)/(1.+0.023*reach*reach);
    }
    let sourceR=length(rel-dir*srcDist)/max(select(0.093,0.039,laser),cam.up.w*2.*srcDist/cam.frame.y);
    if srcDist>front && srcDist<limit+0.19 {
        energy+=5.6*exp(-sourceR*sourceR)+0.28*exp(-sourceR*0.61);
    }
    return vec4f(v.light.rgb*energy,0.);
}

@vertex fn screen_vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {
    return vec4f(vec2f(f32((i<<1u)&2u),f32(i&2u))*2.-1.,0.,1.);
}
fn sky(dir:vec3f)->vec3f {
    if cam.env.x<0.5 {return vec3f(0.002,0.004,0.009)*(0.45+exp(-abs(dir.y)*7.));}
    let h=max(dir.y,0.);
    let sun=max(dot(dir,normalize(SUN)),0.);
    let p=dir.xz/(h+0.07)*vec2f(1.5,2.7)+cam.frame.z*0.014;
    let clouds=noise(p)*0.54+noise(p*2.4)*0.27+noise(p*5.6)*0.13+noise(p*13.)*0.06;
    let coverage=smoothstep(0.38,0.77,clouds)*smoothstep(0.,0.15,h);
    var c=mix(vec3f(0.99,0.36,0.135),vec3f(0.073,0.13,0.32),smoothstep(0.,0.52,h));
    c+=vec3f(1.28,0.51,0.17)*pow(sun,10.);
    c=mix(c,vec3f(0.15,0.095,0.14)+vec3f(0.51,0.19,0.085)*pow(sun,12.),coverage);
    return c+vec3f(1,0.74,0.4)*(1.6*pow(sun,160.)+16.*smoothstep(0.9996,0.9998,sun));
}
@fragment fn screen_fs(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    let uv=pixel.xy/cam.frame.xy;
    var at=uv;
    let rd=ray(uv);
    let z=textureLoad(depth,vec2i(pixel.xy),0);
    let water=cam.env.x>0.5 && rd.y<0. && cam.eye.y+rd.y*NEAR/max(1.-z,1e-7)<cam.env.y;
    if water {
        let p=cam.eye.xyz+rd*(cam.env.y-cam.eye.y)/rd.y;
        let ripple=noise(p.xz*vec2f(1.3,13.)+cam.frame.z*0.42)-0.5;
        at+=vec2f(0.001,0.009)*ripple;
    }
    let base=textureSampleLevel(hdr,filter_sampler,at,0.);
    var c=base.rgb;
    if base.a<0.99 {
        let d=normalize(ray(at));
        c+=sky(vec3f(d.x,abs(d.y),d.z))*(1.-base.a);
    }
    if water {
        if cam.eye.w>0. {c+=textureSampleLevel(reflection,filter_sampler,at,0.).rgb;}
        c=c*vec3f(0.26,0.34,0.43)+vec3f(0.002,0.004,0.009);
    }
    c+=textureLoad(direct,vec2i(pixel.xy),0).rgb;
    if cam.eye.w>0. {c+=textureSampleLevel(volume,filter_sampler,uv,0.).rgb;}
    var glow=vec3f(0.);
    for(var i=0;i<12;i++) {
        let a=f32(i)*2.39996;
        let off=vec2f(cos(a),sin(a))*(1.1+f32(i*i)*0.14)/cam.frame.xy;
        var g=textureSampleLevel(direct,filter_sampler,uv+off,0.).rgb;
        if cam.eye.w>0. {g+=textureSampleLevel(volume,filter_sampler,uv+off,0.).rgb;}
        glow+=max(g-0.26,vec3f(0.));
    }
    c+=glow*0.023;
    c*=1.15-0.76*dot(uv-0.5,uv-0.5);
    c=c/(1.+c);
    if cam.env.w>0.5 {c=pow(c,vec3f(1./2.2));}
    return vec4f(c,1.);
}
