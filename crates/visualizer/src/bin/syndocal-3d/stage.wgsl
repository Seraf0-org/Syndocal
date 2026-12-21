// Linear HDR, metres, Y up. Stage and all articulated lamp parts share a pipeline.
struct View {
    eye:vec4f, right:vec4f, up:vec4f, forward:vec4f,
    frame:vec4f, // dimensions, time, haze density
    env:vec4f,   // work / inspection, indirect sample count, scale, gamma
    selection:vec4f,
}
@group(0) @binding(0) var<uniform> cam: View;
@group(0) @binding(1) var depth:texture_depth_2d;
@group(0) @binding(2) var hdr:texture_2d<f32>;
@group(0) @binding(3) var filter_sampler:sampler;
@group(0) @binding(4) var direct:texture_2d<f32>;
@group(0) @binding(5) var volume:texture_2d<f32>;
@group(0) @binding(6) var glow:texture_2d<f32>;
@group(0) @binding(7) var halo_tex:texture_2d<f32>;
struct Bounce { position:vec4f, color:vec4f }
@group(0) @binding(8) var<uniform> bounce:array<Bounce,18>;
@group(0) @binding(9) var normals:texture_2d<f32>;
const NEAR=0.025;

fn view(p:vec3f)->vec3f {
    let v=p-cam.eye.xyz;
    return vec3f(dot(v,cam.right.xyz)/cam.right.w,dot(v,cam.up.xyz)/cam.up.w,dot(v,cam.forward.xyz));
}
fn ray(uv:vec2f)->vec3f {
    let xy=(uv-0.5)*vec2f(2,-2);
    return cam.forward.xyz+cam.right.xyz*cam.right.w*xy.x+cam.up.xyz*cam.up.w*xy.y;
}
fn hash(p:vec2f)->f32 {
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
    @location(2) @interpolate(flat) color:vec4f,
    @location(3) emitter:vec3f,
}
@vertex fn solid_vs(@location(0) p:vec3f,@location(1) n:vec3f,@location(2) c:vec4f,
                    @location(3) x:vec4f,@location(4) y:vec4f,@location(5) z:vec4f,
                    @location(6) emit:vec4f)->Solid {
    let world=vec3f(x.w,y.w,z.w)+x.xyz*p.x+y.xyz*p.y+z.xyz*p.z;
    let normal=x.xyz*n.x/max(dot(x.xyz,x.xyz),1e-6)+y.xyz*n.y+z.xyz*n.z;
    let q=view(world);
    return Solid(vec4f(q.xy,q.z-NEAR,q.z),world,normal,c,emit.xyz);
}
fn spec(n:vec3f,l:vec3f,v:vec3f,p:f32)->f32 {
    return pow(max(0.,dot(normalize(l+v),n)),p);
}
struct Surface {
    @location(0) radiance:vec4f,
    @location(1) normal:vec4f,
}
// Stage-space irradiance. Keep the source direction for the broad, colored
// highlights on the truss even if the emitter itself is behind the camera.
fn bounced(p:vec3f,n:vec3f,eye:vec3f,albedo:vec3f,polish:f32)->vec3f {
    var sum=vec3f(0.);
    let reflection=reflect(-eye,n);
    for(var i=0u;i<u32(cam.env.y);i++){
        let delta=bounce[i].position.xyz-p;
        let d2=dot(delta,delta);
        let l=delta*inverseSqrt(max(d2,1e-6));
        let grazing=0.18+0.82*max(dot(n,l),0.);
        let h=max(dot(reflection,l),0.);
        let h4=h*h*h*h;
        let specular=polish*(0.06+1.12*h4*h4);
        sum+=bounce[i].color.rgb*(albedo*grazing+specular)/(1.12+d2);
    }
    return sum;
}
@fragment fn solid_fs(v:Solid)->Surface {
    let p=v.pos;
    let n=normalize(v.normal);
    let eye=normalize(cam.eye.xyz-p);
    let k=v.color.a;
    // The demo drape is a one-sided backdrop. Keep the reverse orbit clear.
    if k==2. && cam.eye.z < -5.35 {discard;}
    let metal=k==6.;
    let glass=k==5. || k==4.;
    let inspection=cam.env.x>1.5;
    let key=normalize(vec3f(-0.58,0.78,0.46));
    let rim=normalize(vec3f(0.48,0.62,-0.56));
    let fill=normalize(vec3f(0.36,-0.23,0.75));
    let shine=select(select(48.,118.,metal),210.,glass);
    let fres=pow(1.-max(0.,dot(eye,n)),4.);
    let cool=vec3f(0.48,0.67,1.);
    let warm=vec3f(1.,0.84,0.69);
    let diffuse=vec3f(0.115+0.06*n.y)+warm*max(0.,dot(n,key))*0.85+
        cool*max(0.,dot(n,rim))*1.24+cool*max(0.,dot(n,fill))*0.34;
    let highlights=spec(n,key,eye,shine)*warm*0.52+spec(n,rim,eye,shine)*cool*1.6+
        spec(n,fill,eye,shine)*cool*0.34;
    let polish=select(select(0.095,0.54,metal),0.87,glass);
    let level=select(0.057,0.76,cam.env.x>0.5);
    var albedo=v.color.rgb;
    if k==4. {albedo=vec3f(0.012,0.032,0.055);}
    var col=level*(diffuse*albedo+(highlights+cool*fres*0.14)*polish);
    if glass || metal {
        // Softbox reflections on the curved optics and machined rims.
        let r=reflect(-eye,n);
        let strip=smoothstep(0.92,0.98,r.y+0.36*r.x);
        col+=level*polish*(vec3f(0.61,0.81,1.)*strip+vec3f(0.12,0.19,0.32)*smoothstep(0.91,1.,-r.x));
    }
    if k==4. {
        let facing=max(0.,dot(eye,n));
        col+=v.emitter*v.color.rgb*(0.62+pow(facing,3.)*select(36.,1.9,inspection));
    }
    if k==3. {col=v.color.rgb;}
    if k==2. {col*=0.31;}
    let uv=p.xz*vec2f(0.5,1.);
    let tile=abs(fract(uv-0.5)-0.5)/max(fwidth(uv),vec2f(0.0001));
    let floor=k==1. && n.y>0.95;
    if floor {
        let seam=smoothstep(0.04,0.66,min(tile.x,tile.y));
        let rough=noise(p.xz*vec2f(15.,62.));
        albedo*=(0.84+0.3*rough)*(0.65+0.35*seam);
        col=albedo*level*vec3f(0.41,0.48,0.69);
    }
    if !inspection && k!=3. {
        col+=bounced(p,n,eye,albedo,select(polish,0.20,floor));
    }
    return Surface(vec4f(col,select(1.,2.,floor)),vec4f(n*0.5+0.5,polish));
}

struct Light {
    @builtin(position) clip:vec4f,
    @location(0) @interpolate(flat) start:vec4f,
    @location(1) @interpolate(flat) axis:vec4f,
    @location(2) @interpolate(flat) light:vec4f,
    @location(3) @interpolate(flat) reduced:u32,
    @location(4) @interpolate(flat) plane:vec4f,
    @location(5) @interpolate(flat) deck:f32,
    @location(6) @interpolate(flat) par:vec2f,
}
@vertex fn beam_vs(@builtin(vertex_index) i:u32,@location(0) origin:vec4f,
                   @location(1) axis:vec4f,@location(2) light:vec4f,@location(3) plane:vec4f,@location(4) par:vec2f)->Light {
    let mirror=(i/6u)%2u!=0u;
    let signY=select(1.,-1.,mirror);
    let flip=vec4f(1.,signY,1.,1.);
    let deck=select(0.,origin.y-plane.w,plane.y>0.99);
    let reflected=origin*flip+vec4f(0.,select(0.,2.*deck,mirror),0.,0.);
    let a=view(reflected.xyz);
    // Bound the visible part of the cone. On a perpendicular receiver its
    // furthest point is the deck, even if the nominal throw is much longer.
    let extra=select(0.,0.13,mirror);
    let slope=(light.w-abs(origin.w))/max(axis.w,1e-6);
    let incidence=-dot(axis.xyz,plane.xyz);
    let tangent=sqrt(max(0.,1.-incidence*incidence));
    let closing=incidence-slope*tangent;
    var extent=axis.w;
    if closing>0.0001 && plane.w>0. {
        extent=min(extent,(plane.w+0.02+(abs(origin.w)+extra)*tangent)/closing);
    }
    let b=view(reflected.xyz+axis.xyz*flip.xyz*extent);
    let corner=array<vec2f,6>(vec2f(0,-1),vec2f(1,-1),vec2f(0,1),vec2f(0,1),vec2f(1,-1),vec2f(1,1))[i%6u];
    var pos=vec2f(-2.);
    let maxRadius=(abs(origin.w)+slope*extent)*1.11+extra;
    if a.z>abs(origin.w)+NEAR && b.z>maxRadius+NEAR {
        let p=a.xy/a.z; let q=b.xy/b.z;
        let delta=q-p;
        let along=select(vec2f(1.,0.),normalize(delta),length(delta)>1e-6);
        let normal=vec2f(-along.y,along.x);
        let pixel=10./min(cam.frame.x,cam.frame.y);
        let focal=1./min(cam.up.w,cam.right.w);
        let ar=abs(origin.w)*1.1+extra;
        let pa=ar*(focal+length(p))/max(0.01,a.z-ar)+pixel;
        let pb=maxRadius*(focal+length(q))/max(0.01,b.z-maxRadius)+pixel;
        // Viewed down the beam the far disk can surround the near disk.
        // Both ends must include both projected radii, also at zero tilt.
        let span=length(delta);
        let bound=mix(min(-pa,span-pb),max(pa,span+pb),corner.x);
        pos=p+along*bound+normal*corner.y*max(pa,pb);
    } else if max(a.z,b.z)+light.w>0. {
        pos=vec2f(corner.x*2.-1.,corner.y);
    }
    if mirror && (origin.w<0. || (cam.eye.w>0.5 && light.w>2.6) || origin.y<deck) {pos=vec2f(-2.);}
    return Light(vec4f(pos,0.,1.),reflected,axis*flip,light,i/6u,plane*flip,deck,par);
}

fn density(p:vec3f)->f32 {
    let wind=cam.frame.z*vec2f(0.089,-0.047);
    let st=p.xy+vec2f(0.51,-0.33)*p.z+wind;
    let billow=noise(st*0.78);
    let plume=noise(st*vec2f(1.9,3.6)+billow*1.42+wind*0.72);
    let fleck=noise(st*vec2f(5.8,8.8)+plume*1.6);
    return 0.52+0.48*billow+0.32*plume+0.16*fleck;
}

// Intersect the sightline with a finite expanding cone in metres.
// Shift the quadratic to the point nearest the axis to retain precision
// on long, sub-pixel laser paths. Clip to the first opaque surface.
@fragment fn beam_fs(v:Light)->@location(0) vec4f {
    let reduced=v.reduced>=2u;
    let mirror=v.reduced%2u==1u;
    let uv=v.clip.xy/select(cam.frame.xy,ceil(cam.frame.xy*0.5),reduced);
    let line=ray(uv);
    let dir=normalize(line);
    let px=vec2i(uv*cam.frame.xy);
    let surfaceDist=NEAR*length(line)/max(1.-textureLoad(depth,px,0),1e-7);
    let hitPos=cam.eye.xyz+dir*surfaceDist;
    if mirror && (abs(hitPos.y-v.deck)>0.012 || textureLoad(hdr,px,0).a<1.5) {discard;}
    let deckDist=(cam.eye.y-v.deck)/max(1e-7,-dir.y);
    let rel=v.start.xyz-cam.eye.xyz;
    let f=v.axis.xyz;
    let extent=v.axis.w;
    let laser=v.start.w<0.;
    let r=abs(v.start.w);
    let slope=(v.light.w-r)/extent;
    let mu=dot(dir,f);
    let along=dot(rel,f);
    let ortho=dir-f*mu;
    let ds=max(dot(ortho,ortho),1e-9);
    let ends=(along+vec2f(0.,extent))/select(mu,1e-7,abs(mu)<1e-7);
    var lo=max(select(NEAR,deckDist,mirror),min(ends.x,ends.y));
    var hi=min(select(surfaceDist,1e4,mirror),max(ends.x,ends.y));
    // Clip the shaft against the first receiver in light space, including
    // oblique spots. A camera-depth test alone lets light cross the stage.
    let side=v.plane.w-dot(rel,v.plane.xyz);
    let rate=dot(dir,v.plane.xyz);
    if rate>1e-6 {lo=max(lo,(-0.004-side)/rate);}
    else if rate< -1e-6 {hi=min(hi,(-0.004-side)/rate);}
    else if side< -0.004 {discard;}
    if lo>=hi {discard;}
    let center=clamp(dot(rel-f*along,ortho)/ds,lo,hi);
    let at=center*mu-along;
    let off=center*dir-rel-f*at;
    let pixel=max(1e-5,cam.up.w*select(2.,4.,reduced)*center/cam.frame.y);
    let radius=r+slope*at;
    let aa=select(pixel*0.37,pixel*0.93,laser)+select(0.,0.125,mirror);
    let rr=radius+aa;
    let dr=mu*slope;
    let a=ds-dr*dr;
    let b=dot(ortho,off)-rr*dr;
    let c=dot(off,off)-rr*rr;
    let discriminant=b*b-a*c;
    if discriminant<0. && a>0. { discard; }
    let root=sqrt(max(0.,discriminant));
    let den=select(a,1e-8,abs(a)<1e-8);
    var start=lo;
    var end=hi;
    if a>0. {
        start=max(lo,center+(-b-root)/den);
        end=min(hi,center+(-b+root)/den);
    } else if discriminant>=0. {
        if mu>0. {start=max(lo,center+(-b-root)/den);}
        else {end=min(hi,center+(-b+root)/den);}
    }
    if end<=start {discard;}
    let mid=(start+end)*0.5;
    let t=clamp(mid*mu-along,0.,extent);
    let rad=r+slope*t;
    let dist=length(mid*dir-rel-f*t);
    let h=dist/(rad+aa);
    let path=end-start;
    let edge=1.-smoothstep(0.68,1.,t/extent);
    let transmit=exp(-0.018*cam.frame.w*(t+mid));
    let phase=0.58+0.72*mu*mu+1.2*pow(max(0.,mu),6.);
    var energy=0.;
    if laser {
        let lineWidth=sqrt(rad*rad+pixel*pixel*0.32);
        let profile=exp(-1.85*dist*dist/(lineWidth*lineWidth));
        energy=3.3*profile*(rad/lineWidth)*min(2.,path/(rad+aa))*edge;
    } else {
        let par=v.par.x>0.;
        let effective=select(rad,max(r,v.par.x*t),par);
        let spread=effective/r;
        let power=1./(0.44+0.56*spread*spread);
        var pattern=(1.-0.43*h*h)*(1.-smoothstep(select(0.7,0.44,slope>0.09),1.,h));
        if par {pattern=exp2(-pow(dist/max(effective,aa),v.par.y))*(1.-smoothstep(0.89,1.,h));}
        let integral=min(path,6.*effective)/(2.*r);
        let haze=density(cam.eye.xyz+dir*mid);
        energy=0.74*phase*power*pattern*integral*haze*edge;
    }
    energy*=transmit*cam.frame.w;
    // Source attenuation and footprint use the same lens, angle and depth as the shaft.
    let reach=surfaceDist*mu-along;
    if !mirror && reach>0.03 && reach<extent && side+rate*surfaceDist>= -0.009 {
        let size=r+slope*reach;
        let impact=dir*surfaceDist-rel;
        let radial=length(impact-f*reach)/max(size,pixel);
        if radial<1.1 {
            let surface=textureLoad(hdr,px,0);
            let floor=surface.a>1.5;
            var footprint=(1.-smoothstep(select(0.67,0.33,slope>0.09),1.,radial))*(1.-0.52*radial*radial);
            var effective=size;
            if v.par.x>0. {
                effective=max(r,v.par.x*reach);
                footprint=exp2(-pow(radial*size/max(effective,pixel),v.par.y))*(1.-smoothstep(0.89,1.,radial));
            }
            let rough=0.7+0.45*noise((cam.eye.xyz+dir*surfaceDist).xz*vec2f(37.,119.));
            let packed=textureLoad(normals,px,0);
            let n=normalize(packed.xyz*2.-1.);
            let facing=max(-dot(n,f),0.);
            let sheen=pow(max(0.,dot(reflect(f,n),-dir)),select(36.,24.,floor));
            let brdf=select(0.65*facing+packed.w*sheen*2.3,rough*(facing+sheen*2.6),floor);
            energy+=footprint*brdf*select(3.2/(1.+6.7*effective*effective),8.,laser)*exp(-0.025*reach);
        }
    }
    if mirror {
        let grain=noise(hitPos.xz*vec2f(17.,28.));
        energy*=0.086*(0.68+grain*0.64)*smoothstep(0.,0.15,-dir.y);
    }
    return vec4f(energy*v.light.rgb,0.);
}

fn triangle(i:u32)->vec4f {
    return vec4f(vec2f(f32((i<<1u)&2u),f32(i&2u))*2.-1.,0.,1.);
}
@vertex fn screen_vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {return triangle(i);}
@vertex fn bloom_vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {return triangle(i);}
fn lights(uv:vec2f)->vec3f {
    var col=textureSampleLevel(direct,filter_sampler,uv,0.).rgb;
    if cam.eye.w>0. {col+=textureSampleLevel(volume,filter_sampler,uv,0.).rgb;}
    return col;
}
@fragment fn bloom_fs(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    let uv=pixel.xy/ceil(cam.frame.xy*0.25);
    var lum=vec3f(0.);
    for (var y=-2;y<=2;y++) {
        for (var x=-2;x<=2;x++) {
            let offset=vec2f(f32(x),f32(y));
            let st=uv+offset*2.45/cam.frame.xy;
            let src=lights(st)+textureSampleLevel(hdr,filter_sampler,st,0.).rgb;
            lum+=max(src-0.084,vec3f(0.))*exp(-0.32*dot(offset,offset));
        }
    }
    return vec4f(lum*0.111,1.);
}
@vertex fn blur_vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {return triangle(i);}
@fragment fn blur_fs(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    let uv=pixel.xy/ceil(cam.frame.xy/12.);
    var sum=vec3f(0.);
    for(var y=-4;y<=4;y++) {
        for(var x=-4;x<=4;x++) {
            let off=vec2f(f32(x),f32(y));
            sum+=textureSampleLevel(glow,filter_sampler,uv+off*7.3/cam.frame.xy,0.).rgb*exp(-0.135*dot(off,off));
        }
    }
    return vec4f(sum*0.046,1.);
}

// Depth discontinuities around hardware give small-scale contact shading.
// Use paired neighbours so that a smooth inclined surface does not shadow itself.
fn ambient(pixel:vec2f)->f32 {
    let z=textureLoad(depth,vec2i(pixel),0);
    let d=NEAR/max(1.-z,1e-7);
    var obscured=0.;
    for(var i=0;i<8;i++){
        let a=f32(i)*2.40;
        let off=vec2f(cos(a),sin(a))*(2.2+f32(i)*1.85);
        let dz=NEAR/max(1.-vec2f(textureLoad(depth,vec2i(pixel+off),0),
            textureLoad(depth,vec2i(pixel-off),0)),vec2f(1e-7));
        let range=d*length(off)*cam.up.w*2./cam.frame.y;
        let delta=(d-dz)/range;
        let occlusion=smoothstep(vec2f(0.10),vec2f(0.97),delta)*(1.-smoothstep(vec2f(3.),vec2f(12.),delta));
        obscured+=max(0.,occlusion.x+occlusion.y-0.65*smoothstep(0.12,1.,-min(delta.x,delta.y)));
    }
    return 1.-min(0.73,obscured*0.077);
}
@fragment fn screen_fs(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    let local=pixel.xy-vec2f(cam.forward.w,cam.env.z);
    let uv=local/cam.frame.xy;
    let base=textureLoad(hdr,vec2i(local),0);
    let bg=select(vec3f(0.0016,0.0035,0.008),vec3f(0.055,0.068,0.091)*(0.48+uv.y),cam.env.x>1.5);
    var surface=base.rgb;
    if base.a>0. && (cam.env.x>0.5 || base.a<1.5) {surface*=ambient(local);}
    var c=select(bg,surface,base.a>0.)+lights(uv);
    var halo=textureSampleLevel(glow,filter_sampler,uv,0.).rgb*0.18;
    let wide=textureSampleLevel(halo_tex,filter_sampler,uv,0.).rgb;
    var fog=vec3f(0.);
    for(var i=0;i<10;i++) {
        let a=f32(i)*2.399963;
        let delta=vec2f(cos(a),sin(a))/cam.frame.xy;
        halo+=textureSampleLevel(glow,filter_sampler,uv+delta*(2.1+f32(i)*0.69),0.).rgb*0.012;
        fog+=textureSampleLevel(halo_tex,filter_sampler,uv+delta*(14.+f32(i)*2.89),0.).rgb*0.1;
    }
    c+=halo+wide*0.24+fog*0.19;
    c*=1.11-0.84*dot(uv-0.5,uv-0.5);
    // Filmic shoulder, slight highlight desaturation, retain deep saturated blues.
    c=(c*(2.51*c+0.03))/(c*(2.43*c+0.59)+0.14);
    c=clamp(c,vec3f(0.),vec3f(1.));
    if cam.selection.w>0. {
        let p=view(cam.selection.xyz);
        if p.z>NEAR {
            let screen=(0.5+vec2f(0.5,-0.5)*p.xy/p.z)*cam.frame.xy;
            let delta=abs(local-screen);
            let ring=abs(length(delta)-clamp(0.16*cam.frame.y/(cam.up.w*p.z),13.,65.));
            let mark=min(ring,select(20.,min(delta.x,delta.y),max(delta.x,delta.y)<5.));
            c=mix(c,vec3f(0.002),1.-smoothstep(1.4,2.6,mark));
            c=mix(c,vec3f(1.,0.64,0.06),1.-smoothstep(0.65,1.55,mark));
        }
    }
    if cam.env.w>0.5 {c=pow(c,vec3f(1./2.2));}
    return vec4f(c,1.);
}

@group(0) @binding(0) var ui_tex:texture_2d<f32>;
@vertex fn ui_vs(@builtin(vertex_index) i:u32)->@builtin(position) vec4f {return triangle(i);}
@fragment fn ui_fs(@builtin(position) pixel:vec4f)->@location(0) vec4f {
    return textureLoad(ui_tex,vec2i(pixel.xy),0);
}
