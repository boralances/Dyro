import * as T from 'three'
const orbitPose=b=>Array.from({length:7},(_,i)=>window.dyroShow.camera(b,i))
function layout(box,light){
let state=9197,r=()=>((state=Math.imul(1664525,state)+1013904223>>>0)/4294967296)
function tower(x,z,w,d,h){
let s=r()*90+1
box(x,h/2,z,w,h,d,s)
let top=h
for(let j=0;j<(s%5|0);j++){
let a=h*(.035+r()*.06);w*=.79;d*=.79
box(x,top+a/2,z,w,a,d,s);top+=a
}
box(x,top+2,z,w*.6,4,d*.55,-1)
if(h>135&&s%3<1.6){
let mast=8+r()*32
box(x,top+mast*.5,z,.85,mast,.85,-2);light(x,top+mast,z,2,9)
}
}
for(let side of [-1,1]){
for(let i=0;i<31;i++){
let z=1120+i*58
for(let j=0;j<7;j++)tower(side*(90+j*62+r()*9),z,32+r()*21,36+r()*18,55+r()**1.4*237)
}
box(side*305,1,1990,500,2,1800,-1)
for(let z=1095;z<2800;z+=12){
light(side*55,4,z,0,4);box(side*56,2,z,.4,4,.4,-1)
}
for(let z=-320;z<1100;z+=65)for(let i=0;i<4;i++)tower(side*(610+i*61),z,40+r()*19,44+r()*16,50+r()*190)
box(side*780,1,380,420,2,1460,-1)
for(let z=-350;z<1100;z+=12)light(side*571,5,z,1,6)
}
for(let j=0;j<7;j++)for(let i=-33;i<=33;i++){
let x=i*54+r()*8,z=-400-j*59
let h=(45+r()**2*(j?195:85))*(.65+.6*Math.abs(Math.sin(x*.0035)))
tower(x,z,28+r()*23,36+r()*19,h)
}
box(0,1,-750,3700,2,780,-1)
for(let i=-160;i<161;i++)light(i*10,4,-359,i%4===0?1:0,6)
box(0,21,-274,1220,5,12,-1)
for(let x of [-420,-210,0,210,420]){
for(let dz of [-5,5])box(x,44,-274+dz,4,88,3,-1)
for(let y of [37,70,83])box(x,y,-274,5,3,14,-1)
light(x,90,-274,2,8)
for(let i=0;i<70;i++){
let xx=x+i*3,y=33+50*(i/35-1)**2
light(xx,y,-274,1,11);light(xx,24,-268,0,9)
if(i%3===0)box(xx,(y+22)/2,-274,.65,y-22,.65,-2)
}}
}
window.startBay=function(canvas,sky,year){
let renderer=new T.WebGLRenderer({canvas,alpha:false,antialias:true,powerPreference:'high-performance'})
const scene=new T.Scene(),cam=new T.PerspectiveCamera(60,1,.4,5000),ref=cam.clone(),rt=new T.WebGLRenderTarget(768,432)
let skyTex=new T.CanvasTexture(sky);skyTex.generateMipmaps=false;skyTex.minFilter=T.LinearFilter;scene.background=skyTex
let time={value:0},flash={value:0},beat={value:0},buildings=[],lights=[]
layout((...a)=>buildings.push(a),(...a)=>lights.push(a))
let geo=new T.BoxGeometry(),attrs=new Float32Array(buildings.length*4)
let mat=new T.ShaderMaterial({uniforms:{time,flash},vertexShader:`
attribute vec4 spec;
varying vec3 pos,n; varying vec2 st; varying float seed;
void main(){
vec4 p=instanceMatrix*vec4(position,1.);
pos=p.xyz;n=normal;seed=spec.w;
st=uv*vec2(abs(normal.x)>.5?spec.z:spec.x,spec.y);
gl_Position=projectionMatrix*viewMatrix*p;
}`,fragmentShader:`
uniform float time,flash; varying vec3 pos,n;varying vec2 st; varying float seed;
float noise2(vec2 p){vec3 q=fract(vec3(p.xyx)*.1031);q+=dot(q,q.yzx+33.33);return fract((q.x+q.y)*q.z);}
void main(){
float dist=length(cameraPosition-pos);
vec3 v=normalize(cameraPosition-pos);
vec3 col=vec3(.019,.035,.071)+.023*max(n.y,0.);
if(seed>0.&&abs(n.y)<.5){
 vec2 grid=st/vec2(1.48+mod(seed,1.36),3.42);
 vec2 tile=floor(grid),u=fract(grid);
 float room=noise2(floor(tile/vec2(3.,1.))+seed);
 float occ=noise2(tile+seed);
 float row=noise2(vec2(tile.y,seed));
 float on=step(.48+.23*row,room*.77+.23*occ);
 float glass=smoothstep(.035,.09,u.x)*(1.-smoothstep(.93,.99,u.x))*smoothstep(.12,.2,u.y)*(1.-smoothstep(.78,.92,u.y));
 float aa=smoothstep(.32,1.3,length(fwidth(grid)));
 vec3 lamp=mix(vec3(1.,.62,.29),vec3(.5,.79,1.),step(.46,noise2(vec2(seed,row))));
 float shear=dot(reflect(-v,n),vec3(.47,.75,.35));
 float skyline=smoothstep(-.22,.44,shear+.08*sin(17.*shear+seed));
 float fres=pow(1.-abs(dot(n,v)),2.);
 col+=vec3(.07,.12,.19)*(.15+skyline+fres)*(.52+.48*glass);
 col+=lamp*mix(glass*(.25+.72*occ)*on,.106,aa)*(.7+.3*row);
 float stripe=step(.89,fract(seed))*step(.87,fract(grid.x/6.));
 col+=stripe*vec3(.05,.28,.43);
 col+=vec3(.04,.07,.14)*flash*(.5+glass);
 if(st.y<.48)col+=lamp*.38;
float band=abs(fract((pos.y-.08*abs(pos.x)-time*24.)/140.)-.5);
float trim=1.-smoothstep(.002,.017,band);
col+=mix(vec3(.03,.65,1.),vec3(1.,.39,.08),step(.5,fract(seed)))*trim*(.24+flash*.37);

}
if(seed< -1.5)col+=vec3(.14,.21,.31);
float fog=1.-exp(-dist*.00049);
col=mix(col,vec3(.116,.152,.255)+vec3(.12,.045,.016)*exp(-pos.y*.014),fog*.85);
gl_FragColor=vec4(col,1.);
}`})
let mesh=new T.InstancedMesh(geo,mat,buildings.length)
buildings.forEach(([x,y,z,w,h,d,s],i)=>{mesh.setMatrixAt(i,new T.Matrix4().makeScale(w,h,d).setPosition(x,y,z));attrs.set([w,h,d,s],i*4)})
geo.setAttribute('spec',new T.InstancedBufferAttribute(attrs,4));scene.add(mesh)
let text=document.createElement('canvas');text.width=340;text.height=100
let pen=text.getContext('2d');pen.font='900 110px Arial';pen.fillStyle='white';pen.textAlign='center';pen.fillText(year,170,89,330)
let px=pen.getImageData(0,0,340,100).data
for(let y=1;y<100;y+=2)for(let x=1;x<340;x+=2)if(px[(y*340+x)*4+3]>100)lights.push([(x-170)*3.97,374-(y-50)*3.97,-155,3,24])
let dots=new T.BufferGeometry()
dots.setAttribute('position',new T.Float32BufferAttribute(lights.flatMap(v=>v.slice(0,3)),3))
dots.setAttribute('typeSize',new T.Float32BufferAttribute(lights.flatMap(v=>v.slice(3)),2))
let size={value:1},aspect={value:1}
let bulbs=new T.Points(dots,new T.ShaderMaterial({uniforms:{beat,size,aspect},transparent:true,depthWrite:false,blending:T.AdditiveBlending,vertexShader:`
attribute vec2 typeSize;uniform float beat,size,aspect;varying vec3 lightColor;
void main(){
vec3 p=position;float brightness=1.;
lightColor=typeSize.x==0.?vec3(1.,.55,.17):typeSize.x==1.?vec3(.2,.78,1.):vec3(1.,.08,.04);
if(typeSize.x>2.5){
float r=fract(sin(dot(p.xy,vec2(13.13,78.3)))*43561.);
float phase=6.28318*r+beat*.28;
float a=smoothstep(.1,7.8,beat-1.3*r);
p.x*=min(1.,aspect/1.72);
p.z+=sin(p.x*.006+beat*.15)*24.;
p.y+=cos(beat*.4+p.x*.01)*6.;
p=mix(vec3(520.*cos(phase),45.+r*190.,-170.+350.*sin(phase)),p,a);
brightness=smoothstep(.1,2.5,beat)*(1.-step(53.,beat))*(1.+.6*smoothstep(49.,53.,beat));
float pulse=exp(-5.*fract(beat));
float sweep=pow(.5+.5*cos(p.x*.008-beat*1.5708),5.);
lightColor=mix(vec3(.05,.65,1.),vec3(1.,.52,.12),smoothstep(13.,41.,beat));
lightColor=mix(lightColor,vec3(1.,.92,.82),sweep*.8)*brightness*(.8+.44*pulse);
}
vec4 mv=viewMatrix*vec4(p,1.);
gl_PointSize=clamp(typeSize.y*size/max(1.,-mv.z),2.,48.);
gl_Position=projectionMatrix*mv;
}`,fragmentShader:`
varying vec3 lightColor;
void main(){vec2 q=gl_PointCoord-.5;float d=dot(q,q);gl_FragColor=vec4(lightColor*(1.8*exp(-260.*d)+.46*exp(-28.*d)),1.);}
`}))
dots.frustumCulled=false;scene.add(bulbs)
let water=new T.Mesh(new T.PlaneGeometry(8000,8000),new T.ShaderMaterial({uniforms:{time,flash,skyMap:{value:skyTex},image:{value:rt.texture},mirror:{value:new T.Matrix4()}},vertexShader:`
uniform mat4 mirror;varying vec4 reflection;varying vec3 coord;
void main(){vec4 p=modelMatrix*vec4(position,1.);coord=p.xyz;reflection=mirror*p;gl_Position=projectionMatrix*viewMatrix*p;}`,fragmentShader:`
varying vec4 reflection;varying vec3 coord;uniform sampler2D image,skyMap;uniform float time,flash;
float hash(vec2 p){return fract(sin(dot(p,vec2(34.41,51.51)))*15432.);}
float noise(vec2 p){vec2 i=floor(p),f=fract(p);f=f*f*(3.-2.*f);return mix(mix(hash(i),hash(i+vec2(1,0)),f.x),mix(hash(i+vec2(0,1)),hash(i+1.),f.x),f.y);}
void main(){
 vec2 uv=reflection.xy/reflection.w*.5+.5;
 vec2 q=coord.xz*vec2(.12,.72);
 float t=time*.52;
 float n=noise(q+vec2(t,-t))+.55*noise(q*2.4-vec2(t,2.*t))+.24*noise(q*6.+t)-.9;
 float k=clamp(cameraPosition.y/length(coord-cameraPosition),.01,.85);
 uv+=vec2(.016*n,.032*n+.011*sin(q.y*.71+t))*(.42+2.*k);
 vec3 col=texture2D(image,clamp(uv,.002,.998)).rgb;
 col=col*(.81-.38*k)+vec3(.002,.013,.033)+vec3(.025,.058,.086)*max(0.,n);
float haze=smoothstep(1500.,3250.,length(coord-cameraPosition));
 vec2 skyUV=vec2(reflection.x,-reflection.y)/reflection.w*.5+.5;
 col=mix(col,pow(texture2D(skyMap,skyUV).rgb,vec3(.454545)),haze);
 gl_FragColor=vec4(col,1.);
}`}))
water.rotation.x=-Math.PI/2;scene.add(water)
const beams=[]
const beamGeo=new T.PlaneGeometry(1,1,1,1)
for(const side of [-1,1])for(let i=0;i<9;i++){
 const beam=new T.Mesh(beamGeo,new T.ShaderMaterial({
 uniforms:{flash,shade:{value:new T.Vector3(...(i%3===0?[1,.45,.13]:side<0?[.08,.65,1]:[.64,.19,1]))},beat},
 transparent:true,depthWrite:false,side:T.DoubleSide,blending:T.AdditiveBlending,
 vertexShader:`
 varying vec2 tex;
 void main(){tex=uv;vec3 q=position;q.x*=1.+uv.y*11.;q.y+=.5;gl_Position=projectionMatrix*modelViewMatrix*vec4(q,1.);}
 `,fragmentShader:`
 uniform vec3 shade;uniform float flash,beat;varying vec2 tex;
 void main(){
 float x=abs(tex.x-.5)*2.;
 float d=(.16*exp(-4.*x*x)+.35*exp(-80.*x*x))*pow(1.-tex.y,1.7);
 float pulse=.65+.44*flash+.28*exp(-6.*fract(beat));
 gl_FragColor=vec4(shade*d*pulse,1.);
 }`}))
 beam.scale.set(i%3===0?4:2,390+75*(i%3),1)
 let candidates=buildings.filter(b=>b[0]*side>260&&b[0]*side<710&&b[2]<120&&b[2]>-510&&b[6]===-1&&b[4]===4)
 let roof=candidates.sort((a,b)=>Math.hypot(a[0]-side*(305+39*i),a[2]+405-63*i)-Math.hypot(b[0]-side*(305+39*i),b[2]+405-63*i))[0]
 beam.position.set(roof[0],roof[1]+2,roof[2])
 scene.add(beam);beams.push([beam,i,side])
}
const formation=[]
for(let side of [-1,1])for(let row=0;row<6;row++)for(let j=0;j<68;j++)formation.push(side,row,j/67)
for(let i=0;i<170;i++)formation.push(i%2?-1:1,7,i/170)
let motionGeo=new T.BufferGeometry()
motionGeo.setAttribute('position',new T.Float32BufferAttribute(formation,3))
const movers=new T.Points(motionGeo,new T.ShaderMaterial({
 uniforms:{size,beat,aspect,time},depthWrite:false,transparent:true,blending:T.AdditiveBlending,
 vertexShader:`
 uniform float size,beat,aspect,time;
 varying vec3 col;
 void main(){
 float dir=position.x;float row=position.y;float u=position.z;
 vec3 pos;float scale;
 if(row>6.){
 float x=mod(u*1280.+dir*time*(14.+fract(u*11.)*11.),1200.)-600.;
 pos=vec3(x,25.,-274.+dir*4.);
 col=dir>0.?vec3(1.,.14,.035):vec3(.76,.91,1.);
 scale=8.;
 }else{
 float t=beat;
 float a=smoothstep(5.,12.,t-row*.34-u*1.7)*(1.-smoothstep(46.,53.,t+u));
 float wave=sin(3.14159*u);
 float wing=dir*(439.+u*(359.-row*25.));
 float high=371.+(1.-row*.28)*(142.*u+54.*wave)+sin(t*.46+u*3.)*wave*36.;
 float ring=6.283185*(u*.5+t*.017+row*.008)+(dir<0.?3.14159265:0.);
 float move=smoothstep(17.,23.,t)*(1.-smoothstep(29.,35.,t));
 pos=mix(vec3(wing,high,-158.+wave*85.),vec3(605.*cos(ring),371.+(187.+row*5.)*sin(ring),-162.+105.*cos(ring)),move);
 pos.x*=min(1.,aspect/1.72);
 pos.y=mix(93.,pos.y,a);pos.z-=100.*(1.-a);
 float ripple=pow(.5+.5*cos(u*12.-t*1.5708+row*.52),6.);
 col=mix(vec3(.07,.5,1.),vec3(1.,.53,.12),smoothstep(21.,40.,t));
 col=mix(col,vec3(1.,.95,.78),ripple)*a*(.58+.42*exp(-5.*fract(t)));
 scale=19.;
 }
 vec4 mv=viewMatrix*vec4(pos,1.);
 gl_PointSize=clamp(scale*size/max(1.,-mv.z),2.,36.);
 gl_Position=projectionMatrix*mv;
 }`,fragmentShader:`
 varying vec3 col;
 void main(){vec2 q=gl_PointCoord-.5;float d=dot(q,q);gl_FragColor=vec4(col*(1.7*exp(-190.*d)+.55*exp(-24.*d)),1.);}
 `
}))
movers.frustumCulled=false;scene.add(movers)

const droneOrigins=lights.filter(v=>v[3]===3).flatMap(v=>v.slice(0,3))
const blastGeo=new T.InstancedBufferGeometry()
blastGeo.setAttribute('position',new T.Float32BufferAttribute(droneOrigins,3))
const copies=Math.ceil(2097152/(droneOrigins.length/3))
blastGeo.instanceCount=copies
blastGeo.setAttribute('batch',new T.InstancedBufferAttribute(Float32Array.from({length:copies},(_,i)=>i),1))
const titleMask=document.createElement('canvas')
titleMask.width=2048;titleMask.height=710
const ink=titleMask.getContext('2d')
ink.textAlign='center';ink.fillStyle='white';ink.font='900 240px Arial'
ink.fillText('HAPPY NEW YEAR',1024,206,2020)
ink.font='900 580px Arial';ink.fillText(String(year),1024,683,1780)
const dotsMask=ink.getImageData(0,0,2048,710).data
let map=new Uint8Array(256*256*4),seed=2027
const random=()=>((seed=Math.imul(seed,1664525)+1013904223>>>0)/4294967296)
for(let i=0;i<map.length;){
 let x=random()*2048|0,y=random()*710|0
 if(dotsMask[(y*2048+x)*4+3]<128)continue
 map[i++]=x>>8;map[i++]=x&255;map[i++]=y>>8;map[i++]=y&255
}
const layoutMap=new T.DataTexture(map,256,256,T.RGBAFormat,T.UnsignedByteType)
layoutMap.needsUpdate=true

const explosion=new T.Points(blastGeo,new T.ShaderMaterial({
 uniforms:{beat,aspect,letters:{value:layoutMap}},transparent:true,depthWrite:false,blending:T.AdditiveBlending,
 vertexShader:`
 attribute float batch;uniform highp sampler2D letters;
 uniform float beat,aspect;
 varying vec3 tint;
 float hash(uint x){x^=x>>16;x*=0x7feb352du;x^=x>>15;x*=0x846ca68bu;x^=x>>16;return float(x)/4294967295.;}
 void main(){
 uint id=uint(gl_VertexID)*4096u+uint(batch);
 float r=hash(id+138u),s=hash(id+49u),v=hash(id+101u),q=hash(id+771u);
 
 float rewinding=smoothstep(60.,71.7,beat);
 float timeSince=clamp((beat-53.)/1.8,0.,1.666667)*(1.-rewinding);
 float form=smoothstep(64.+q*3.5,72.,beat);
 float t=max(0.,timeSince-.025*q);
 vec3 p=position;p.x*=min(1.,aspect/1.72);
 p.z+=sin(p.x*.006+53.*.15)*24.;
 p.y+=cos(53.*.4+p.x*.01)*6.;
 float a=r*6.2831853,vertical=2.*s-1.,rad=sqrt(max(0.,1.-vertical*vertical));
 vec3 dir=vec3(rad*cos(a),vertical,rad*sin(a));
 float speed=45.+700.*v*v;
 float reach=(1.-exp(-1.24*t))*speed;
 p+=dir*reach+vec3(p.x*.48,(p.y-374.)*.62,140.)*(1.-exp(-1.9*t));
 p.y+=56.*t-47.*t*t;
 p.x+=12.*t*t+sin(3.*t+q*6.)*t*4.;
 uint ci=(id*747796405u+2891336453u);ci=(ci^(ci>>16u))&65535u;
 vec4 data=texelFetch(letters,ivec2(int(ci&255u),int(ci>>8u)),0)*255.;
 vec2 pixel=vec2(data.x*256.+data.y,data.z*256.+data.w);
 float scale=min(1.,aspect/1.72);
 vec3 targetPos=vec3((pixel.x-1024.+4.*(r-.5))*.78*scale,477.-(pixel.y-355.+4.*(q-.5))*.69,-135.+(s-.5)*32.);
 p=mix(p,targetPos,form);
 p.y+=sin(form*3.14159265)*(55.+95.*v);
 p.z+=sin(form*3.14159265)*(r-.5)*420.;
 vec4 mv=viewMatrix*vec4(p,1.);
 float blink=pow(.5+.5*cos(13.*t+q*120.),6.);
 float tail=1.-smoothstep(1.+1.9*q,2.1+2.1*q,t);
 float spark=step(.985,q)*blink;
 float alpha=(.035+.19*smoothstep(.05,1.,t))*(.35+blink+v)*tail;
 tint=mix(vec3(1.,.22,.015),vec3(1.,.88,.38),s)*alpha+vec3(1.,.84,.38)*spark*tail;
 
 float sweep=pow(.5+.5*cos(targetPos.x*.006-max(0.,beat-72.)*1.4),7.);
 vec3 finalColor=mix(vec3(1.,.41,.045),vec3(1.,.92,.54),s*.79+sweep*.21);
 if(pixel.y<239.)finalColor=mix(vec3(.72,.88,1.),vec3(1.,.97,.77),sweep);
 float twinkle=pow(.5+.5*sin(q*115.+max(0.,beat-72.)*3.),9.);
 tint=mix(tint,finalColor*(.16+.24*v+.48*twinkle+.1*sweep),form);
 float nearSpark=1.-smoothstep(25.,285.,-mv.z);
 float angular=abs(sin((beat-56.)*1.5707963-.76*sin((beat-56.)*1.5707963)));
 float overlap=smoothstep(56.,56.6,beat)*(1.-smoothstep(59.5,60.,beat));
 tint*=1.-.63*overlap*angular*angular;
 tint*=mix(1.,.34,nearSpark)*(1.-form)+form;
 gl_PointSize=clamp((1.25+spark*4.)*1130./max(60.,-mv.z),1.,7.+11.*nearSpark*step(.99,r));
 gl_PointSize=mix(gl_PointSize,1.35+twinkle*step(.97,s)*4.,form);
 gl_Position=projectionMatrix*mv;
 }`,
 fragmentShader:`varying vec3 tint;void main(){vec2 q=gl_PointCoord-.5;gl_FragColor=vec4(tint*max(0.,1.-4.*dot(q,q)),1.);}`
}))
explosion.frustumCulled=false;scene.add(explosion)
let gate=0
for(let x=0;x<170;x++)if(px[(50*340+x)*4+3]>100){gate=x;break}
let digitWidth=Math.min(330,pen.measureText(String(year)).width)/4
let center=170-digitWidth*.5
let leftEdge=Math.floor(center),rightEdge=Math.ceil(center)
while(leftEdge>0&&px[(50*340+leftEdge)*4+3]<100)leftEdge--
while(rightEdge<339&&px[(50*340+rightEdge)*4+3]<100)rightEdge++
const channel=((leftEdge+rightEdge)*.5-170)*3.97
const hoops=[]
for(let i=0;i<9;i++){
 let hoop=new T.Mesh(new T.TorusGeometry(1,.005,5,100),new T.MeshBasicMaterial({color:i%2?0xffb53b:0x67ebff,transparent:true,blending:T.AdditiveBlending,depthWrite:false}))
 scene.add(hoop);hoops.push(hoop)
}

let W,H
return (p,bass)=>{
if(W!==sky.width||H!==sky.height){
W=sky.width;H=sky.height;aspect.value=W/H
renderer.setSize(Math.min(W,1920),Math.min(H,1080),false)
rt.setSize(Math.ceil(Math.min(W,1920)*.57),Math.ceil(Math.min(H,1080)*.57))
}
let realBeat=window.dyroShow.music_beat(p),b=window.dyroShow.film_beat(realBeat),[x,y,z,yaw,pitch,fov,bank]=orbitPose(realBeat)
time.value=b>=-216&&b<100?120+(b<56?p:b<60?56/1.8:(b-4)/1.8):performance.now()*.001;beat.value=b;flash.value=bass+(b>=0&&b<54?Math.exp(-6*(b%1)):0)
for(let [beam,i,side] of beams){
 let phase=b>=-216&&b<54?b:time.value*.72
 beam.rotation.z=side*((i-4)*.135+.25*Math.sin(phase*Math.PI/8+i*.21))
 beam.rotation.x=.14*Math.sin(phase*Math.PI/16+i*.32)
 beam.visible=b> -100||b< -216
}

let focus=T.MathUtils.smoothstep(b,60,72)
pitch+=.097*focus*T.MathUtils.smoothstep(b,67,72)
if(b>=72){
 let t=(b-72)/1.8
 let hit=Math.exp(-4*t)
 flash.value+=hit*2.2+(b<84?.45*Math.exp(-5*(b%1)):0)
 fov+=6*hit*Math.sin(t*7)
 bank+=hit*.016*Math.sin(t*37);y+=hit*10*Math.sin(38*t)
}
let pass=T.MathUtils.smoothstep(b,22,29)*(1-T.MathUtils.smoothstep(b,39,45))
let tunnelX=channel*Math.min(1,W/H/1.72)
x+=(tunnelX+120)*pass
let blast=Math.max(0,b-53)/1.8
if(b>=53&&b<55){
 let thump=Math.sin(blast*35)*Math.exp(-6*blast)
 y+=thump*6;bank+=thump*.011;flash.value+=1.85*Math.exp(-7*blast)
}
for(let i=0;i<hoops.length;i++){
 let hoop=hoops[i]
 hoop.visible=b>25&&b<41
 if(!hoop.visible)continue
 hoop.position.set(tunnelX,374,-274+i*37)
 let r=66+6*Math.sin(i*.95-b*Math.PI*.5)
 hoop.scale.set(r*Math.min(1,W/H/1.72),r*1.23,1)
 hoop.material.opacity=pass*(.15+.42*Math.pow(.5+.5*Math.cos(i-b*3.14159),4))
}
cam.position.set(x,y,z);cam.rotation.set(pitch,-yaw,bank,'YXZ')
cam.aspect=W/H;cam.fov=fov;cam.updateProjectionMatrix();cam.updateMatrixWorld()
size.value=Math.min(H,1080)*.5/Math.tan(fov*Math.PI/360)
ref.copy(cam);ref.position.y=-y;ref.rotation.set(-pitch,-yaw,-bank,'YXZ');ref.updateMatrixWorld()
water.material.uniforms.mirror.value.multiplyMatrices(ref.projectionMatrix,ref.matrixWorldInverse)
skyTex.needsUpdate=true
explosion.visible=b>=53;blastGeo.instanceCount=Math.ceil(copies/12);water.visible=false;renderer.setRenderTarget(rt);renderer.render(scene,ref)
blastGeo.instanceCount=b>75?Math.ceil(copies/5):copies;water.visible=true;renderer.setRenderTarget(null);renderer.render(scene,cam)
}
}


