
const $=id=>document.getElementById(id),c=$('sky'),g=c.getContext('2d'),sel=$('preview'),D=$('digits'),tau=Math.PI*2,{sin,cos,PI}=Math
const showPlan=window.dyroShow;
const local=new Date();
const year=showPlan.year_for(local.getFullYear(),local.getMonth()+1,local.getDate(),local.getHours());
const target=+new Date(year,0,1);
let mock=null,w,h,last=-1,old='',start=performance.now();
const names='First light|Silk tide|Polar veil|Sun shower|Moon orbit|Glass peaks|Drifting snow|Blue vortex|Velvet dunes|Meteor garden|Solar crown|Crystal lattice|Starfall|Twin helix|Electric sea|Golden rain|Celestial gears|Prism valley|Fireflies|Spiral galaxy|Rose current|Comet trails|Eclipse|Neon peaks|Ember storm|Gravity well|Plasma waves|Diamond rush|Supernova|Light tunnel|Phoenix|Stardust|Infinity|Tidal surge|Hyperdrive|Solar flare|Event horizon|Ignition|Midnight bloom'.split('|')
const times=Array.from({length:39},(_,slot)=>showPlan.scene_time(slot))

times.forEach((s,i)=>sel.add(new Option((s>=3600?s/3600+'h':s?s/60+'m':'Midnight')+' · '+names[i],s)))
const cues=['Midnight bloom','Singularity','Twin stars','Solar eruption','Crystal fracture','Neon vortex','Thunder crown','Orbital collision','Prism tunnel','Gravity well','Launch sequence']

const clamp=x=>Math.min(1,Math.max(0,x))
function show(s,p,L,R,H,k,t){
g.save()
const paint=(a,d=0,l=68)=>'hsla('+(H+d)+',100%,'+l+'%,'+clamp(a)+')'
function beam(x,y,X,Y,a,d=0,b=1){
g.strokeStyle=paint(a,d,76);g.lineWidth=b;g.beginPath();g.moveTo(x,y);g.lineTo(X,Y);g.stroke()
}
function halo(x,y,r,a,d=0,ratio=1){
g.save();g.translate(x,y);g.scale(1,ratio)
let b=g.createRadialGradient(0,0,0,0,0,r)
for(let [v,z,l] of [[0,1,99],[.09,.95,82],[.27,.52,58],[.6,.13,54],[1,0,45]])b.addColorStop(v,paint(a*z,d,l))
g.fillStyle=b;g.fillRect(-r,-r,r*2,r*2);g.restore()
}
function hoop(r,a,d,b=1){
g.lineWidth=b;g.strokeStyle=paint(a,d);g.beginPath();g.arc(0,0,Math.max(.1,r),0,tau);g.stroke()
}
if(s>10){
for(let j=0;j<2;j++){
g.save();g.scale(j?-1:1,1)
let x=w*.42,y=h*.14*sin(t*.5+k+j*PI)
halo(x,y,L*.43,.28,j?155:0)
for(let i=0;i<32;i++){
g.beginPath();let q=i/32
for(let b=0;b<=75;b++){
let v=b/75,A=v*(3+k%7)+t*.42+j*PI+q*.65
let X=x+L*(.08*sin(A)+.05*sin(2*A+t*.3)+.11*q+.04*cos(v*10+k))
g.lineTo(X,h*(v-.5))
}
g.lineWidth=i%8?.8:1.6;g.strokeStyle=paint(.12*(1-q)+.02,j?155:0,75);g.stroke()
}
g.restore()
}
g.restore();return
}
let e=1-(1-clamp(p))**3
if(!s){
let a=clamp(p/1.35),wave=1-(1-a)**3
if(p<6){
halo(0,0,L*(.3+wave*1.4),1.8*Math.exp(-p*1.6))
halo(0,0,w*1.2,1.6*Math.exp(-p*1.35),0,.042)
for(let i=0;i<5;i++){
let v=clamp((p-i*.14)/1.7),r=R*(1-(1-v)**3)
if(v>0){hoop(r,.85*(1-v),i*34,2);hoop(r,.14*(1-v),i*34,24)}
}
for(let i=0;i<3100;i++){
let [x,y,z]=dust[i],A=x*tau,d=R*(.22+y*1.45)*(1-Math.exp(-p*(1.25+z)))+p*L*.045
let X=d*cos(A),Y=d*sin(A)+L*.038*p*p,b=(1-clamp(p/(2+z*4)))
let l=.26*Math.exp(-p*2)+.004
beam(X,Y,X-l*d*cos(A),Y-l*d*sin(A)-p*1.6,b*(.4+z),i%5?y*22:165,1+z*2)
}
}
g.restore();return
}
halo(0,0,L*.73,.46)
for(let j=0;j<2;j++)halo((j?1:-1)*w*.38,0,L*.49,.45,j*54)
switch(s){
case 10:
for(let i=0;i<10;i++){
let a=i*tau/10-PI/2,r=L*(.32+.22*e)
g.save();g.rotate(a)
for(let j=0;j<8;j++)beam(r,j-4,R,j*7-28,.23,12,2)
halo(r,0,L*.095,1);g.restore()
}break
case 9:
for(let i=0;i<1500;i++){
let [x,y,z]=dust[i],r=L*(.16+((y+1-p)%1)**2),a=x*tau+4*p+L/r
beam(r*cos(a),r*sin(a),r*1.04*cos(a-.08),r*1.04*sin(a-.08),z,80*y,1.8)
}break
case 8:
for(let j=0;j<18;j++){
let r=R*((j+p*5)%18)/14
g.save();g.rotate(j*.15+p);for(let i=0;i<8;i++){g.rotate(PI/4);beam(r,-r*.415,r,r*.415,.72,j*6,2)}g.restore()
}break
case 7:
for(let i=0;i<7;i++){
g.save();g.rotate(i*tau/7+e*1.7);g.scale(1,.26)
hoop(L*.59,.82,i*23,3);halo(L*.59*cos(p*6),L*.59*sin(p*6),L*.12,1,i*23);g.restore()
}break
case 6:
for(let i=0;i<12;i++){
g.save();g.rotate(i*PI/6+p*.45)
let y=0
for(let j=0;j<31;j++){
let X=L*.19+R*j/31,Y=(dust[(i*31+j+Math.floor(p*9)*37)%1500][0]-.5)*L*.093
beam(X,y,X+R/31,Y,.26,0,10);beam(X,y,X+R/31,Y,.95,-30,2);y=Y
}g.restore()
}break
case 5:
for(let j=0;j<5;j++)for(let i=0;i<240;i++){
let q=i/240,a=j*tau/5+q*4+p*4,r=L*.18+R*q
beam(r*cos(a),r*sin(a),r*cos(a+.08),r*sin(a+.08),.39,q*100,2+q*5)
}break
case 4:
for(let i=0;i<220;i++){
let [x,y,z]=dust[i];g.save();g.rotate(x*tau+p*.44)
let r=L*.16+R*y*(.24+e)
g.beginPath();g.moveTo(r,0);g.lineTo(r+z*L*.2,18*z);g.lineTo(r+z*L*.14,-8);g.closePath();g.fillStyle=paint(.16+z*.45,y*80);g.fill();g.strokeStyle=paint(.8);g.stroke();g.restore()
}break
case 3:
for(let i=0;i<1200;i++){
let [x,y,z]=dust[i],a=x*tau,r=L*.21+R*((y+p)%1)**2
beam(r*cos(a),r*sin(a),r*1.19*cos(a),r*1.19*sin(a),z,y*54,1+z*3)
}hoop(L*(.25+.4*e),.88,16,6);break
case 2:
for(let i=0;i<2;i++){
let a=i*PI+p*4,r=L*(.48-.26*p)
for(let j=0;j<100;j++){let q=j/100;halo(r*cos(a-q*2),r*sin(a-q*2),L*(.115-.1*q),.26*(1-q),i*190)}
halo(r*cos(a),r*sin(a),L*.22,1,i*190)
}break
case 1:
g.globalCompositeOperation='source-over';g.fillStyle='rgba(0,0,6,'+clamp(p*1.35)+')';g.fillRect(-w/2,-h/2,w,h)
g.globalCompositeOperation='lighter'
for(let i=0;i<650;i++){
let [x,y,z]=dust[i],a=x*tau,r=R*(1-p)**2*(.25+y)
beam(r*cos(a),r*sin(a),r*1.28*cos(a),r*1.28*sin(a),z,10,1.5)
}
halo(0,0,L*(.45*(1-p)+.06),1);halo(0,0,w*.8,p**5,0,.012);break
}
g.restore()
}

for(let s of [90,45,30,20,15,10,9,8,7,6,5,4,3,2,1])sel.add(new Option(s+'s · '+(cues[s]||'Finale'),s))
sel.onchange=()=>{last=-1;mock=+sel.value<0?null:Date.now()+1000*sel.value;$('live').hidden=mock===null;old=''}
$('live').onclick=()=>{sel.value=-1;sel.onchange()}
$('expand').onclick=()=>document.fullscreenElement?document.exitFullscreen():document.documentElement.requestFullscreen()
$('zone').textContent=Intl.DateTimeFormat().resolvedOptions().timeZone.replaceAll('_',' ')
function resize(){w=innerWidth;h=innerHeight;let r=Math.min(devicePixelRatio,1.5);c.width=w*r;c.height=h*r;g.scale(r,r)}
onresize=resize;resize()
let stars=Array.from({length:1500},()=>[Math.random(),Math.random(),Math.random()])
const dust=Array.from({length:3800},()=>[Math.random(),Math.random(),Math.random()])
function spectacle(t,k,s,f,H,L,R,age){
const ink=(a,d=0,l=65)=>'hsla('+ (H+d)+',100%,'+l+'%,'+a+')'
function flare(x,y,r,d,a){
g.save();g.translate(x,y);g.scale(r,r)
let b=g.createRadialGradient(0,0,0,0,0,1)
b.addColorStop(0,ink(a,d,97));b.addColorStop(.09,ink(a*.85,d,78));b.addColorStop(.35,ink(a*.25,d));b.addColorStop(1,ink(0,d))
g.fillStyle=b;g.fillRect(-1,-1,2,2);g.scale(5,.04);g.fillRect(-1,-1,2,2);g.restore()
}
function arc(r,a,b,width,paint){
g.lineWidth=width;g.strokeStyle=paint;g.beginPath();g.arc(0,0,r,a,b);g.stroke()
}
g.save()
let radius=Math.min(w*.455,h*.447),spin=t*.095,beat=f?1-((mock??target)-Date.now())%1000/1000:0
if(s){
for(let i=0;i<3;i++){
let r=radius*(1+i*.045),a=spin*(i%2?1:-1)+i*2
arc(r,0,tau,.8,ink(.16))
for(let j=0;j<3;j++){
let p=a+j*tau/3
arc(r,p,p+.48,1,ink(.48,12,80))
flare(r*cos(p),r*sin(p),i===0?14:6,8,.85)
}}
for(let i=0;i<120;i++){
let a=i*PI/60-PI/2,r=radius*.976
arc(r,a,a+.0025,i%10?4:13,ink(i%10?.26:.85))
}
let fraction=f?s/60:(s%60||60)/60
arc(radius,-PI/2,tau*fraction-PI/2,1.8,ink(.88,0,82))
flare(radius*sin(tau*fraction),-radius*cos(tau*fraction),24,0,1)
}
if(!k||k===6||k===12||k===18||k===24||k===30){
for(let j=0;j<3;j++){
let path=x=>h*(.335+.045*sin(7*x+t*.46+j*.8)+.043*cos(11*x-t*.32)-.24*Math.pow(Math.abs(2*x-1),3)+j*.024)
for(let m=0;m<4;m++){
g.beginPath()
for(let i=0;i<=320;i++)g.lineTo(w*(i/320-.5),path(i/320))
g.lineWidth=[38,14,4,1][m];g.strokeStyle=ink([.022,.06,.22,.84][m],j===1?164:-10,70);g.stroke()
}
let x=(t*.045+j*.34)%1;flare(w*(x-.5),path(x),32,j===1?164:0,.93)
}
for(let [x,y,z] of dust){
let q=(y+t*.055)%1,X=(x-.5)*w+15*sin(q*6+x*12),Y=h*(.48-.38*q*q-.21*Math.pow(Math.abs(2*x-1),3)+.054*cos(x*10-t*.38))
g.fillStyle=ink((1-q)*.8,z<.23?165:0,76);g.fillRect(X,Y,z*2,z*2)
}}
for(let i=0;i<18;i++){
let [x,y,z]=stars[i],p=(x+t*(.036+z*.037))%1,X=w*(p*1.6-.8),Y=h*(y-.78+.48*p)
g.beginPath();g.moveTo(X,Y);g.lineTo(X-w*.09,Y-h*.027)
g.strokeStyle=ink(.18,z*160);g.lineWidth=.8;g.stroke();flare(X,Y,4+z*6,z*160,.82)
}
if(f||age<1.4){
let power=f?1-s/60:1
for(let j=0;j<100;j++){
let a=j*2.4+t*.1,r=L*(.24+stars[j][0]*.26),p=(stars[j][1]+t*(.4+power))%1
g.beginPath();g.moveTo((r+p*R)*cos(a),(r+p*R)*sin(a));g.lineTo((r+p*R+L*.26)*cos(a),(r+p*R+L*.26)*sin(a))
g.lineWidth=1+stars[j][2]*5;g.strokeStyle=ink((1-p)*.22*(f?power:Math.max(0,1-age/1.4)),j%2?160:0);g.stroke()
}
if(f)for(let j=0;j<12;j++){let a=j*PI/6+t*(1+power),r=radius*(.86+.1*beat);flare(r*cos(a),r*sin(a),12+28*(1-beat),j%2?155:0,.85)}
}
if(!s){
for(let j=0;j<9;j++){
let v=t*.52+j*.317,p=v%1,m=Math.floor(v)*11+j,X=sin(m*43)*w*.43,Y=cos(m*17)*h*.38
flare(X,Y,90*(1-p)+4,m*47,(1-p)**3)
for(let i=0;i<65;i++){
let a=i*2.4,d=L*.25*(1-(1-p)**4)*(.45+stars[i][0]*.55)
flare(X+d*cos(a),Y+d*sin(a)+p*p*90,5,m*47,(1-p)**1.4)
}}
if(!s&&age>1.6)for(let i=0;i<400;i++){
let [x,y,z]=dust[i];g.save();g.translate((x-.5)*w+35*sin(t*2+i),h*((y+t*(.09+z*.13))%1-.5));g.rotate(i+t*3);g.fillStyle=ink(.76,i*71,72);g.fillRect(0,0,6*cos(t*4+i),9);g.restore()
}}
g.restore()
}

const stage=$('particles'),beatTime=60/108
let painter=null,attempted=false
function cpuYear(){
let m=document.createElement('canvas');m.width=1200;m.height=360
let a=m.getContext('2d');a.font='900 400px Arial';a.textAlign='center';a.fillText(String(year),600,325,1160)
let img=a.getImageData(0,0,1200,360).data,pts=[]
for(let i=0;i<80000;i++){
let x=Math.random()*1200|0,y=Math.random()*360|0
if(img[(y*1200+x)*4+3])pts.push([(x-600)/1200,(y-180)/1200,Math.random()-.5,Math.random()*tau])
}
return (p,hit)=>{
let scale=Math.min(w*.89,h*1.7)*(1+hit*.026),yaw=.24*sin(.78*p),size=Math.max(1,scale*.002)
g.save();g.globalCompositeOperation='lighter'
for(let i=0;i<pts.length;i++){
let [x,y,z,a]=pts[i],f=clamp(1-(p-z*.34)/1.7)**2
let k=scale/(1+x*sin(yaw)*.6)
if(i%400===0)g.fillStyle=['#ffba4bb0','#fff0b688','#ff952995','#87cdff85'][i/400%4]
g.fillRect(k*(x*cos(yaw)+z*.09*sin(yaw)+f*cos(a)),k*(y+z*.016+f*sin(a)),size,size)
}
g.restore()
}}

function makeYear(){
const gl=stage.getContext('webgl2',{alpha:true,antialias:false,premultipliedAlpha:true})
if(!gl){stage.hidden=true;return cpuYear()}
const mask=document.createElement('canvas');mask.width=1600;mask.height=500
const m=mask.getContext('2d');m.font='900 530px Arial';m.textAlign='center';m.fillText(String(year),800,440,1550)
const data=m.getImageData(0,0,1600,500).data,points=new Float32Array(32768*2)
for(let i=0;i<points.length;){
let x=Math.random()*1600|0,y=Math.random()*500|0
if(data[(y*1600+x)*4+3]>120){points[i++]=(x-800)/650;points[i++]=(250-y)/650}
}
const program=gl.createProgram()
function shader(type,src){
let sh=gl.createShader(type);gl.shaderSource(sh,src);gl.compileShader(sh)
if(!gl.getShaderParameter(sh,gl.COMPILE_STATUS))throw Error(gl.getShaderInfoLog(sh))
gl.attachShader(program,sh)
}
shader(gl.VERTEX_SHADER,`#version 300 es
precision highp float;
layout(location=0) in vec2 xy;
uniform vec4 clockSize;
uniform vec3 energy;
out vec4 tint;
float hash(uint x){x^=x>>16;x*=0x7feb352du;x^=x>>15;x*=0x846ca68bu;x^=x>>16;return float(x)/4294967295.;}
void main(){
float t=clockSize.x;
uint id=uint(gl_VertexID+32768*gl_InstanceID);
float a=hash(id+541u),b=hash(id+321147u),c=hash(id+738954u),d=hash(id+7131u);
float z=(a-.5)*.19;
vec3 pos=vec3(xy+(vec2(c,d)-.5)*.017,z);
float chaos=1.-smoothstep(.08,1.48,t-.46*b);
float orbit=b*6.283185+chaos*3.;
pos+=chaos*vec3(cos(orbit)*(1.+c*2.),sin(orbit)*(1.+c*2.),d*2.-1.);
float yaw=.28*sin(t*.78)+chaos*2.;
pos.xz=mat2(cos(yaw),sin(yaw),-sin(yaw),cos(yaw))*pos.xz;
float pitch=.14*cos(t*.98);
pos.yz=mat2(cos(pitch),sin(pitch),-sin(pitch),cos(pitch))*pos.yz;
float k=clockSize.w*(1.+energy.x*.026)*3.7/(3.7-pos.z);
gl_Position=vec4(pos.xy*k/clockSize.yz,0.,1.);
float shine=pow(max(0.,cos(xy.x*3.-t*2.7+xy.y*2.)),12.);
float sparkle=step(.997,d)*pow(max(0.,sin(7.*t+c*200.)),5.);
gl_PointSize=1.+step(.955,b)*1.6+sparkle*6.;
vec3 gold=mix(vec3(.94,.26,.035),vec3(1.,.78,.35),smoothstep(-.08,.1,z));
if(a<.15)gold=vec3(.12,.52,1.);
tint=vec4(mix(gold,vec3(1.,.94,.81),shine*.8+sparkle*.2),min(.94,energy.y*(.55+a+shine+energy.x*.35)+sparkle*.8+chaos*.16));
}`)
shader(gl.FRAGMENT_SHADER,`#version 300 es
precision highp float;
in vec4 tint;
out vec4 pixel;
void main(){vec2 p=gl_PointCoord*2.-1.;float a=tint.a*max(0.,1.-dot(p,p));pixel=vec4(tint.rgb*a,a);}`)
gl.linkProgram(program);if(!gl.getProgramParameter(program,gl.LINK_STATUS))throw Error(gl.getProgramInfoLog(program))
gl.useProgram(program);gl.bindBuffer(gl.ARRAY_BUFFER,gl.createBuffer());gl.bufferData(gl.ARRAY_BUFFER,points,gl.STATIC_DRAW)
gl.vertexAttribPointer(0,2,gl.FLOAT,false,0,0);gl.enableVertexAttribArray(0)
gl.enable(gl.BLEND);gl.blendFunc(gl.ONE,gl.ONE)
const loc=gl.getUniformLocation(program,'clockSize'),power=gl.getUniformLocation(program,'energy')
let layers=64,slow=0,prev=0
return (p,hit)=>{
if(gl.isContextLost())throw Error('GPU unavailable')
let W=c.width,H=c.height,S=Math.min(W*.76,H*1.49)
if(stage.width!==W||stage.height!==H){stage.width=W;stage.height=H;gl.viewport(0,0,W,H)}
if(p>prev&&p-prev>.055&&p-prev<.5)slow++;else slow=Math.max(0,slow-1)
if(slow>=8){layers=Math.max(4,layers/2);slow=0}
prev=p
gl.clear(gl.COLOR_BUFFER_BIT)
gl.uniform4f(loc,p,W,H,S);gl.uniform3f(power,hit,Math.min(.72,.12*S*S/1.9e6*64/layers),0)
gl.drawArraysInstanced(gl.POINTS,0,32768,layers)
}
}
function pyro(p){
let L=Math.min(w,h),hit=Math.exp(-7*(p%beatTime))
if(p>=0){if(!attempted){attempted=true;try{painter=makeYear()}catch{}}
if(painter&&(p<4.2||failedBay&&p>33.2)){try{painter(p,hit)}catch{painter=null}}
stage.hidden=!painter||!stage.getContext('webgl2');D.style.visibility=painter?'hidden':'visible'}
g.save();g.globalCompositeOperation='lighter'
const rnd=n=>{let v=sin(n*32.137+1.7)*14437;return v-Math.floor(v)}
function bloom(x,y,r,hue,alpha){
let b=g.createRadialGradient(x,y,0,x,y,r)
b.addColorStop(0,'hsla('+hue+',100%,84%,'+alpha+')');b.addColorStop(.24,'hsla('+hue+',100%,58%,'+alpha*.37+')');b.addColorStop(1,'hsla('+hue+',100%,50%,0)')
g.fillStyle=b;g.fillRect(x-r,y-r,r*2,r*2)
}
for(let j=Math.max(0,Math.floor((p-3.8)/beatTime));j<=Math.min(83,Math.ceil((p+1.1)/beatTime));j++){if(j>=54&&j<72)continue;
let age=p-j*beatTime,count=window.dyroShow.shell_count(j)
for(let b=0;b<count;b++){
let id=j*7+b+1,x=w*((b+.16+.68*rnd(id))/count-.5),y=h*(j>=72&&Math.abs(x)<.36*w?-.46+.13*rnd(id+20):-.4+.39*rnd(id+20)),hue=window.dyroShow.shell_color(j,b),size=L*(.17+.17*rnd(id+11))*(count===5?1.2:1)
let flight=window.dyroShow.rocket_time(rnd(id+17))
if(age< -flight)continue
if(age<0){
let u=-age/flight,yy=y+(.56*h-y)*u*u,xx=x*(1-.38*u)
for(let k=1;k<=24;k++){
let v=Math.min(1,u+.009*k),X=x*(1-.38*v),Y=y+(.56*h-y)*v*v
g.fillStyle='rgba(255,185,78,'+(1-k/25)+')'
g.fillRect(X+sin(id+k*34)*k*.28,Y,1.7,3.2)
}
g.beginPath();g.moveTo(xx,yy);g.lineTo(xx-x*.025,yy+h*.085*u);g.strokeStyle='#fff5cf';g.lineWidth=2;g.stroke()
bloom(xx,yy,L*.034,38,.96);continue
}
if(p<0)continue
let life=2.25+rnd(id+7)*1.45;if(age>=life)continue
let fade=(1-age/life)**1.7
bloom(x,y,size*1.6,hue,.16*fade);if(age<.24)bloom(x,y,size*.88,hue,1-age/.24)
for(let q=0;q<4;q++){
let a=rnd(id+q*77)*tau,r=size*(.1+.31*age)
bloom(x+cos(a)*r+L*.033*age,y+sin(a)*r-L*.045*age,size*(.27+.38*age),hue,.047*fade)
}
if(age<.19){
let v=age/.19
g.save();g.translate(x,y);g.scale(1,.045);bloom(0,0,size*1.4,hue,.85*(1-v));g.restore()
}
if(age>.10){
g.fillStyle='rgba(255,236,177,'+Math.min(.98,fade*2)+')'
for(let i=0;i<75;i++){
let [q,u,v]=dust[(id*53+i)%dust.length]
if(sin(age*47+i*31)<.25)continue
let r=size*(1-Math.exp(-2.17*age))*(.55+.45*v),a=q*tau
let X=x+cos(a)*r+L*.009*age*age,Y=y+sin(a)*r+L*(.04+.035*u)*age*age
g.fillRect(X,Y,1.5,1.6+u*2)
}}

let N=count>3?135:195
for(let group=0;group<3;group++){
g.beginPath()
for(let i=group;i<N;i+=3){
let [q,u,v]=dust[(id*97+i)%dust.length],a=i*2.39996,rad=Math.sqrt(1-(2*i/N-1)**2),len=size*rad*(.68+.39*u),dx=len*cos(a),dy=len*sin(a)
if(j%6===3){dx*=.84;dy*=1.46}
if(j%6===4){dx*=1.15;dy*=.64}
if(j%6===5&&i%2){dx*=.55;dy*=.55}
if(j%6===2){dx=size*cos(a);dy=size*sin(a)*.61}
if(age>1.25+v*2.5)continue
for(let l=0;l<=4;l++){
let t=Math.max(0,age-l*(.032+.041*u)),d=1-Math.exp(-2.17*t)
let X=x+dx*d+L*.009*t*t,Y=y+dy*d+L*(.035+.021*q)*t*t
if(l===0)g.moveTo(X,Y);else g.lineTo(X,Y)
}}
let color=group===0?42:hue+group*7
g.strokeStyle='hsla('+color+',100%,58%,'+.14*fade+')';g.lineWidth=4;g.stroke()
g.strokeStyle='hsla('+color+',100%,'+(group===0?89:74)+'%,'+Math.min(1,fade*1.75)+')';g.lineWidth=1.3;g.stroke()
}
}}
g.restore()
}

function buildHarbour(){
const layer=(W,H)=>{let b=document.createElement('canvas');b.width=W;b.height=H;return b.getContext('2d')}
let seed=183,rand=()=>((seed=Math.imul(1664525,seed)+1013904223>>>0)/4294967296)
let blocks=[],skins=[],lights=[],fleet=[],mirror=layer(1000,420)
const shades=['#ffbf6e','#69dfff','#a299ff','#fff0cb','#f87c96','#75ffff']
for(let col of shades){
let a=layer(48,48),b=a.createRadialGradient(24,24,0,24,24,24)
b.addColorStop(0,'#ffffff');b.addColorStop(.12,col);b.addColorStop(.29,col+'75');b.addColorStop(1,col+'00');a.fillStyle=b;a.fillRect(0,0,48,48);lights.push(a.canvas)
}
for(let i=0;i<32;i++){
let a=layer(96,512),grad=a.createLinearGradient(0,0,90,512)
grad.addColorStop(0,'#1c2843');grad.addColorStop(.45,'#0d162a');grad.addColorStop(1,'#050917')
a.fillStyle=grad;a.fillRect(0,0,96,512)
let dx=3+(i%4),dy=5+i%4
for(let y=5;y<512;y+=dy){
let lit=rand(),color=rand()<.44?'#ffe4a0':'#9adfff'
for(let x=2;x<94;x+=dx){
a.globalAlpha=rand()<lit*.62?.28+rand()*.72:.075;a.fillStyle=rand()<.78?color:'#ffe3bf';a.fillRect(x,y,dx-1.4,dy*.49)
}
}
a.globalAlpha=.85;a.fillStyle=shades[i%6];a.fillRect(0,0,96,3)
if(i%3===0)for(let x=1;x<96;x+=31)a.fillRect(x,0,1.6,512)
if(i%5===0)for(let y=12;y<512;y+=42)a.fillRect(0,y,96,2)
skins.push(a.canvas)
}
for(let row=0;row<4;row++){
let z=[3.8,2.55,1.76,1.22][row]
for(let x=-5;x<5;){
let width=(.028+rand()*.052)*z*(.62+row*.19),u=Math.abs(x/z)
let high=(.033+rand()**2*.155)*(1+.45*sin(12*u))*[.65,1,.93,.35][row]
if(row===2&&u>.3&&u<.69&&rand()>.65)high=.24+.13*rand()
if(u<.29)high*=.86
blocks.push({x,z:z+rand()*.11,width,height:high*z,tex:rand()*32|0,kind:rand()*5|0})
x+=width*(.8+rand()*.58)
}}
blocks.sort((a,b)=>b.z-a.z)
let stencil=layer(280,76);stencil.fillStyle='white';stencil.font='900 86px Arial';stencil.textAlign='center';stencil.fillText(String(year),140,69,268)
let pix=stencil.getImageData(0,0,280,76).data
for(let y=1;y<76;y+=2)for(let x=1;x<280;x+=2)if(pix[(y*280+x)*4+3]>120)fleet.push([(x-140)/280,(y-38)/280,rand(),rand(),rand()])
function spark(x,y,size,col){g.drawImage(lights[col],x-size/2,y-size/2,size,size)}
function path(x,y,X,Y,col,width){g.beginPath();g.moveTo(x,y);g.lineTo(X,Y);g.strokeStyle=col;g.lineWidth=width;g.stroke()}
let ease=x=>{x=clamp(x);return x*x*(3-2*x)}
return function harbour(t,p){
let time=p>=-120?p:t,flight=p>=-120?ease((p+120)/35):.4
let pan=.21*sin(time*.122)+.075*sin(time*.36)+.18*sin(time*.57)*ease((p+2)/5)*(1-ease((p-21)/10)),rise=.04+.03*cos(time*.155),zoom=1+.055*sin(time*.23)+.115*ease(p/6)-.13*ease((p-19)/10)
let sea=h*(.79+rise*.48),focus=Math.min(w,h*1.72)*zoom,hit=p>=0&&p<30?Math.exp(-6*(p%beatTime)):0
g.save();g.globalCompositeOperation='source-over'
let grad=g.createLinearGradient(0,sea-h*.43,0,sea)
grad.addColorStop(0,'#07103300');grad.addColorStop(.68,'#21366286');grad.addColorStop(.91,'#ad547eb0');grad.addColorStop(1,'#feb569ce');g.fillStyle=grad;g.fillRect(0,sea-h*.43,w,h*.43)
if(p>=0&&p<34){
let sw=Math.min(.79*w,h*1.38),a=ease((p-1.1)/3.7),morph=ease((p-11)/3)*(1-ease((p-15)/3.5)),fade=ease((p-.75)/1.4)*(1-ease((p-30)/3))
stage.style.opacity=String(1-ease((p-1)/2.9)+ease((p-30)/3))
let mid=h*(.385+.02*sin(p*.58))
g.save();g.translate(w/2,mid);g.scale(1,.38);let shade=g.createRadialGradient(0,0,0,0,0,sw*.65);shade.addColorStop(0,'#010313ac');shade.addColorStop(.66,'#01031388');shade.addColorStop(1,'#01031300');g.fillStyle=shade;g.globalAlpha=fade;g.fillRect(-sw,-sw,sw*2,sw*2);g.restore()
g.globalCompositeOperation='lighter'
for(let i=0;i<fleet.length;i++){
let [x,y,r,v,q]=fleet[i],f=ease((a-.18*q)/.82),theta=r*tau+p*.7
let X=(x*cos(.2*sin(p*.65))+.012*sin(p*2+8*x)*morph)*(1+.024*hit),Y=y+.013*sin(p*2+8*x)*morph
let z=1+.24*x*sin(p*.65)
let xx=w*.5+sw*(X*f/z+(1-f)*(.41*cos(theta)*v)+.019*sin(time*.47))
let yy=mid+sw*Y*f/z+(1-f)*(sea-mid-h*.64*v*v+.07*h*sin(theta))
let tone=(Math.floor((x+.5)*4+p/beatTime/4)%4+4)%4
let col=p<10?1:p<19?[0,1,4,2][tone]:p<26?5:0
g.globalAlpha=fade*(.73+.27*cos(p*3+r*7))
spark(xx,yy,sw*(.0125+.003*hit),col)
}
g.globalAlpha=1;g.globalCompositeOperation='source-over'
}else stage.style.opacity='1'
for(let box of blocks){
let {x,z,width,height,tex,kind}=box
let X=w*.5+focus*((x-pan)/z+pan*.46),W=focus*width/z,H=focus*height/z
if(X+W< -30||X>w+30)continue
H*=1-.42*(1-ease((Math.abs((X+W/2)/w-.5)-.31)/.16));H=Math.min(H,h*(.163+.28*ease((Math.abs((X+W/2)/w-.5)-.31)/.17)));let base=sea-h*rise*(1-1/z),Y=base-H
let side=focus*((x-pan)/(z+.75*width)-(x-pan)/z)
g.fillStyle='#070e20';g.fillRect(X,base-2,W,sea-base+3)
for(let tier=0;tier<(kind===1?3:1);tier++){
let xx=X+tier*W*.105,ww=W*(1-tier*.21),yy=tier?Y-H*.086*tier:Y,hh=tier?H*.09:H
let edge=side>0?xx+ww:xx
g.fillStyle='#04091a';g.beginPath();g.moveTo(edge,yy);g.lineTo(edge+side,yy+hh*.035);g.lineTo(edge+side,yy+hh);g.lineTo(edge,yy+hh);g.fill()
if(Math.abs(side)>3)for(let i=1;i<5;i++)path(edge+side*i/5,yy+hh*.05,edge+side*i/5,yy+hh,'#4892b750',.6)
g.drawImage(skins[tex],0,0,96,Math.min(512,Math.max(12,hh*88/ww)),xx,yy,ww,hh+1)
if(z>2||hit>.05){g.fillStyle='rgba(64,95,151,'+(.055*z+.13*hit)+')';g.fillRect(xx,yy,ww,hh)}
}
if(kind<2&&H>h*.08){
let top=Y-H*(kind?.32:.19)
path(X+W*.5,Y,X+W*.5,top,'#9eb7de',1.1)
spark(X+W*.5,top,7+4*sin(t*3+X*.01),4)
}
}
g.globalCompositeOperation='lighter'
for(let i=0;i<100;i++){let x=(i*w*.0101+pan*70+w)%w;spark(x,sea-2,7+4*sin(i*47),i%5===0?1:0)}
g.globalCompositeOperation='source-over'
let sy=sea-h*.043,span=Math.min(w*.22,h*.46)*zoom,mid=w*.5-pan*focus*.44
for(let j=-1;j<=1;j++){
let X=mid+(j-.5)*span
for(let i=0;i<=56;i++){
let u=i/56,xx=X+u*span,yy=sy-span*(.028+.62*(u-.5)**2)
if(i%4===0)path(xx,yy,xx,sy,'#618bb5',.8)
spark(xx,yy,5,1)
}
path(X,sy,X,sy-span*.20,'#071324',5);spark(X,sy-span*.20,7,4)
}
path(0,sy,w,sy,'#070e1b',6);path(0,sy-3,w,sy-3,'#ffcc87',1)
for(let i=0;i<56;i++)spark(((i*113+t*(i%2?18:-14))%w+w)%w,sy-3,5,i%2?0:4)
mirror.drawImage(c,0,0,c.width,sea*c.height/h,0,0,1000,420)
g.fillStyle='#03091b';g.fillRect(0,sea,w,h-sea)
for(let i=0;i<h-sea;i+=1.5){
let q=i/(h-sea),dr=(2+26*q)*(sin(i*1.7+t*1.9)+.5*sin(i*.63-t*2.4)),y=418-412*q**.83
g.globalAlpha=(.62-.28*q)*(.81+.18*sin(i*2.5+t))
g.drawImage(mirror.canvas,0,y,1000,3,dr-42,sea+i,w+84,1.9)
}
g.globalCompositeOperation='lighter'
for(let i=0;i<800;i++){
let [x,y,v]=dust[i];g.globalAlpha=.045+.10*v;g.fillStyle=i%4?'#70bbf7':'#ffc170'
g.fillRect(w*x+sin(i+t)*8,sea+(h-sea)*y,2+v*y*24,.7)
}
g.restore()
}}
let renderBay,harbour,failedBay=false

function frame(ms){
const delta=Date.now()-(mock??target);
const left=-delta/1000,s=showPlan.seconds_left(delta),k=showPlan.scene_index(s);
let progress=s-left,f=k===37,phase=showPlan.quarter(s),t=ms/1000,u=k+phase,mode=k%6
if(s>0&&s<=14&&!attempted){attempted=true;try{painter=makeYear()}catch{}}
if(k!==last){start=ms;last=k}
let age=(ms-start)/1000,H=showPlan.colour(s,k),color=(a,l=70,d=0)=>'hsla('+ (H+d)+',95%,'+l+'%,'+a+')'
if(old!==String(s)){
document.body.classList.toggle('party',!s)
if(s){stage.hidden=true;D.style.visibility='visible'}
old=String(s);$('statusText').textContent=mock===null?'● Live · '+year:'◇ Preview'
$('heading').textContent=!s?'Happy New Year':f?'Until '+year:'New Year '+year
$('scene').textContent=s===0?'Harbour lights':s<=10?cues[s]:f?['Ignition','Lift off','Warp speed','Final countdown'][phase]:names[k]
D.className=!s?'year':f?'solo':''
D.innerHTML=!s?year:f?s:[Math.floor(s/3600),Math.floor(s/60)%60,s%60].map((v,i)=>'<span>'+String(v).padStart(2,'0')+'<label>'+['Hours','Minutes','Seconds'][i]+'</label></span>').join('<em>:</em>')
document.documentElement.style.setProperty('--gold','hsl('+H+',95%,78%)')
if(s===0)D.animate([{opacity:0,transform:'scale(.04)'},{opacity:0,offset:.17},{opacity:1,transform:'scale(1.13)',offset:.64},{opacity:1,transform:'scale(1)'}],1900)
else if(s<=10)D.animate([{opacity:.4,transform:'scale(1.55) rotate('+((s%2?1:-1)*9)+'deg)'},{opacity:1,transform:'scale(.96)',offset:.28},{transform:'scale(1)',offset:.73},{opacity:s===1?0:1,transform:s===1?'scale(.01)':'scale(1.06)'}],1000)
else if(f)D.animate([{transform:'scale(1.12)'},{transform:'scale(1)'}],430)
}
g.globalCompositeOperation='source-over';g.fillStyle='#040511';g.fillRect(0,0,w,h)
function glow(x,y,r,a,d){let b=g.createRadialGradient(x,y,0,x,y,r);b.addColorStop(0,color(a,55,d));b.addColorStop(1,color(0,45,d));g.fillStyle=b;g.fillRect(x-r,y-r,2*r,2*r)}
glow(w*.5,h*.88,w*.62,.19,0);glow(w*.13,h*.17,w*.5,.13,200)
g.globalCompositeOperation='lighter'
for(let [x,y,z] of stars){g.fillStyle=color(.36+.28*sin(t*z+x*54),85);g.fillRect(x*w,y*h,z*1.6,z*1.6)}
g.save();g.translate(w/2,h/2);musicFrame(left);let zoom=1+.044*lowBeat;g.scale(zoom,zoom);g.globalAlpha=.93+.07*air
let R=Math.hypot(w,h)*.55,L=Math.min(w,h),speed=t*(.45+k*.023),n=2+Math.floor(k/6)
function line(x,y,X,Y){g.beginPath();g.moveTo(x,y);g.lineTo(X,Y);g.stroke()}
if(s>10 && (mode===0||mode===5&&!f||k===30)){
for(let j=0;j<66;j++){
let q=j/65;g.strokeStyle=color(.045+.09*q,64,q*32-16);g.beginPath()
for(let i=0;i<=220;i++){
let x=i/220,a=x*(4+n)+speed*.65+q*2,b=sin(a)*.09+sin(x*10-speed+q)*.042
if(mode===5)b=Math.abs(sin(a*2))*.16-.08
let y=h*(.24+q*.19+b-.24*Math.pow(Math.abs(x*2-1),3))
g.lineTo(w*(x-.5),y)
if((i+j*13)%17===0){g.fillStyle=color(.65,77);g.fillRect(w*(x-.5),y+sin(i*j)*18,1.6,1.6)}
}g.stroke()}
}
if(k>0&&s>10){
for(let i=0;i<1250;i++){
let [x,y,z]=stars[i],a=x*tau,r=(y+speed*.09)%1,X,Y,B=1+z*2
g.fillStyle=g.strokeStyle=color(.2+z*.55,60+z*26,z*55-24)
if(f||k===34||k===29){
r=(y+t*(f?.25+phase*.15:.36))%1
let d=R*r*r,A=a+(k===29?4*r:phase===1?r:0)+t*.1
X=d*cos(A);Y=d*sin(A)
if(d>L*.19)line(X,Y,X*(1+.14*r),Y*(1+.14*r))
continue}
if(k===35){a+=sin(t+y*6);X=w*.48*cos(a)*(.8+.22*sin(12*a+t*3));Y=h*.44*sin(a)*(.8+.22*sin(12*a+t*3))}else if(k===36){a+=t*2+r*6;X=R*(1.2-r)*cos(a);Y=R*(1.2-r)*sin(a)}else if(k===31){a+=t*.45;X=w*.45*cos(a)*sin(y*PI);Y=h*.45*sin(a)*sin(y*PI)}
else if(k===32){X=w*.46*sin(a);Y=h*.35*sin(a*2+t*.55)+y*20}
else if(k===33){X=w*(x-.5);Y=h*(.31*sin(x*7+t*2)+.13*sin(x*16-t*3)+y*.08)}
else if(k===25){a=y*16+t+x*.5+i%3*tau/3;X=w*.54*y*cos(a);Y=h*.53*y*sin(a)}
else if(k===26){X=w*(x-.5);Y=h*.4*sin(x*10+t+y*2)*cos(t*.6+x*5)}
else if(k===27){X=w*.42*Math.sign(cos(a))*cos(a)**2;Y=h*.43*Math.sign(sin(a))*sin(a)**2;X*=r*2;Y*=r*2}
else switch(mode){
case 1:a+=speed*.35+y*n;X=w*.59*y*cos(a);Y=h*.46*y*sin(a*n/2+speed*.4);break
case 2:X=(x-.5)*w;Y=h*(.29*sin(x*n+speed)+.16*cos(x*9-speed)+y*.13);break
case 3:X=w*(x-.5)+sin(r*6+speed)*n*9;Y=h*(r-.5);line(X,Y,X+n,Y-z*n*3);continue
case 4:a+=speed/(1+y);X=w*.44*cos(a);Y=h*.41*sin(a);X+=L*.06*cos(n*a+speed)*y;Y+=L*.06*sin(n*a+speed)*y;break
case 5:X=w*(x-.5);Y=h*(.5-r);B*=sin(r*PI);break
default:X=w*(x-.5);Y=h*(.42-r*.65+sin(x*n+speed)*.11);B*=1-r
}g.fillRect(X,Y,B*(1+air),B*(1+air))}
}
if(s>10&&(f||age<2)){let p=f?1-(((mock??target)-Date.now())%1000)/1000:age/2
for(let j=0;j<3;j++){g.strokeStyle=color((1-p)*.46,80);g.beginPath();g.arc(0,0,L*(.29+p*.48+j*.016),0,tau);g.stroke()}}
if(k===28){
for(let j=0;j<9;j++){let v=t*.52+j*.317,p=v%1,m=Math.floor(v)*11+j,X=sin(m*43)*w*.43,Y=cos(m*17)*h*.38
glow(X,Y,L*.2,(1-p)*.32,m*47)
for(let i=0;i<120;i++){let a=i*2.4,d=L*.25*(1-(1-p)**4)*(.45+stars[i][0]*.55)
g.strokeStyle=color((1-p)**1.5,75,m*47);line(X+d*cos(a),Y+d*sin(a)+p*p*90,X+d*.92*cos(a),Y+d*.92*sin(a)+p*p*90-3)}}}
if(s>10)spectacle(t,k,s,f,H,L,R,age);show(s,progress,L,R,H,k,t);if(!s){
let pyTime=window.dyroShow.firework_time(progress);if(pyTime>=0)pyro(pyTime)
else if(failedBay&&painter){try{painter(progress,0)}catch{painter=null;stage.hidden=true;D.style.visibility="visible"}}
}else accents(left,s,progress,k,L,R,t,H);coronas(s,progress,k,L,R,t,H);spectrum(left,L,H);if(left>0&&left<=1.1)pyro(-left);g.restore();if(!failedBay){
try{
if(!renderBay)renderBay=window.startBay($('bay3d'),c,year)
renderBay(-left,lowBeat)
let realFilmBeat=window.dyroShow.music_beat(-left),filmBeat=window.dyroShow.film_beat(realFilmBeat),glint=filmBeat>=72?.85*Math.exp(-3.7*(filmBeat-72)):filmBeat>=53?Math.exp(-4.8*(filmBeat-53)):0
document.body.classList.toggle('diving',!!showPlan.hide_title(filmBeat))
document.body.style.setProperty('--blast',glint)
document.body.style.setProperty('--bar',h*showPlan.letterbox(filmBeat)+'px')
$('bay3d').hidden=false
stage.style.opacity=String(s?0:1-clamp((progress-.9)/2.8))
}catch(e){console.warn(e);failedBay=true;$('bay3d').hidden=true}
}
if(failedBay){if(!harbour)harbour=buildHarbour();harbour(t,-left);if(left<=-46.66667){stage.style.opacity=0;D.style.visibility="visible"}}requestAnimationFrame(frame)}
requestAnimationFrame(frame)
const calls=Array.from({length:18},(_,i)=>window.dyroShow.announcement(i))
const words=['Two minutes to midnight','Ninety seconds','One minute remaining','Forty-five seconds','Thirty seconds','Twenty seconds','Count with me','Ten','Nine','Eight','Seven','Six','Five','Four','Three','Two','One','Happy New Year!']
const caption=$('callout'),synth=globalThis.speechSynthesis,chooser=$('speaker')
let voiceEnd=null,said=-1,spoken=null,available=[],timer=null
function refreshVoices(){
if(!synth){$('voiceState').textContent='Speech unavailable in this browser';return}
let selected=chooser.value
let grade=v=>Number(v.localService)*3+Number(/David|Mark\b|Guy|George|James|Daniel|Ryan|Christopher|Eric|Andrew|Aaron|Fred|Alex\b|Thomas|Brian|Arthur|Male\b/i.test(v.name))*8
available=synth.getVoices().filter(v=>/^en/i.test(v.lang)).sort((a,b)=>grade(b)-grade(a))
chooser.length=1
for(let v of available)chooser.add(new Option(v.name,v.voiceURI))
chooser.value=available.some(v=>v.voiceURI===selected)?selected:''
$('voiceState').textContent=available.length?'Auto · '+available[0].name:'Using browser default'
}
function hush(){
if(spoken&&synth)synth.cancel()
spoken=null
}
function announce(i){if(calls[i]===0&&stadiumBuffer&&stadiumGain.gain.value>0){hush();return}
if(!synth||!armed)return
hush()
let n=calls[i],u=new SpeechSynthesisUtterance(n===0?'Happy New Year!!!':words[i]+(n<=10?'!':'.'))
let v=available.find(v=>v.voiceURI===chooser.value)||available[0]
if(v)u.voice=v
u.lang=v?.lang||'en-US'
u.pitch=n===0?.8:n<=10?.51+.018*(10-n):.57
u.rate=n===0?.88:n<=10?1.08:.9
u.volume=n===0?1:n<=10?.91:.83
u.onend=()=>{if(spoken===u)spoken=null}
u.onerror=ev=>{if(spoken===u&&!['interrupted','canceled'].includes(ev.error)){$('voiceState').textContent='Speech failed · try another voice';spoken=null}}
spoken=u;synth.speak(u)
}
function voices(){
let end=mock??target
if(end!==voiceEnd||!armed){clearTimeout(timer);timer=null;hush();voiceEnd=end;said=-1}
if(!armed||!synth)return
let left=end-Date.now()
for(let i=said+1;i<calls.length;i++){
let wait=left-calls[i]*1000
if(wait>0){
if(wait<1500&&timer===null)timer=setTimeout(()=>{timer=null;voices()},wait)
break
}
said=i
if(wait>-showPlan.voice_window(calls[i]))announce(i)
}}
if(typeof document!=='undefined'&&synth){
refreshVoices();synth.addEventListener?.('voiceschanged',refreshVoices)
}
function coronas(s,p,k,L,R,t,H){
if(s===1&&p>.66)return
g.save()
let cycle=s?1-p:Math.max(0,1-p/3),drive=s<=10?1:s<=120?.7:.32
let shape=(s<=10?s:k)%6,phase=t*(.18+drive*.33)
if(s===1)g.globalAlpha=1-p*1.5
for(let j=0;j<2;j++){
let a=(j?1:-1)*phase
g.save();g.rotate(a)
let rad=L*(.405+j*.045+drive*.045*cycle)
for(let z=0;z<3;z++){
g.beginPath()
for(let i=0;i<=240;i++){
let b=i*PI/120,u=b*(shape+3)+phase*3
let wave=[sin(u),Math.abs(cos(u)),sin(u)*cos(3*b+phase),Math.pow(sin(u),5),sin(u+sin(5*b)),cos(u)*sin(u*2)][shape]
let r=rad+L*(.022+.027*drive)*wave
g.lineTo(r*cos(b),r*sin(b))
}
g.strokeStyle='hsla('+(H+j*155)+',98%,'+(z===2?81:57)+'%,'+([.035,.095,.48][z]*(drive+.25))+')'
g.lineWidth=[18,6,1.3][z];g.stroke()
}
g.restore()
}
if(s<=120){
for(let i=0;i<72;i++){
let [x,y,z]=dust[i],A=x*tau+phase*.32,d=L*.27+R*((y+t*(.11+.14*drive))%1),r=2+z*5*drive
g.save();g.translate(d*cos(A),d*sin(A));g.rotate(A+t*z)
g.fillStyle='hsla('+(H+z*80)+',100%,83%,'+(.25+.48*z)+')'
g.beginPath()
for(let b=0;b<8;b++){let q=b%2?.19:1;g.lineTo(q*r*cos(b*PI/4),q*r*sin(b*PI/4))}
g.fill();g.restore()
}}
g.restore()
}
function accents(left,s,p,k,L,R,t,H){
let idx=calls.findIndex(n=>left<=n&&left>n-(n===0?4:n<=10?1:2.9))
let title=idx<0?'':words[idx]
if(caption.textContent!==title){
caption.textContent=title
if(title)caption.animate([{opacity:0,transform:'translateY(8px)'},{opacity:1,transform:'translateY(0)'}],140)
}
g.save()
let energy=idx<0?0:Math.exp(-2.9*(calls[idx]-left)),r=L*(.38+.025*energy)
if(s===1)g.globalAlpha=(1-p)**2
if(s>0){
for(let i=0;i<100;i++){
let a=i*tau/100+t*.08,v=(.5+.5*sin(a*(3+k%9)+t*2))*(.6+.4*cos(a*13-t*3))
let len=L*(.006+v*(.023+.12*energy)),x=cos(a),y=sin(a)
g.strokeStyle='hsla('+(H+v*45)+',98%,76%,'+(.23+energy*.72)+')'
g.lineWidth=1+energy*2;g.beginPath();g.moveTo(x*r,y*r);g.lineTo(x*(r+len),y*(r+len));g.stroke()
}
}
if(idx>=0||s===0){
let age=idx<0?-left:calls[idx]-left
for(let i=0;i<160;i++){
let [x,y,z]=dust[i],a=tau*x+age*.25,radius=(s?L*.29:0)+R*(1-Math.exp(-age*2))*(.45+y)
g.fillStyle='hsla('+(H+z*110)+',95%,80%,'+energy+')'
g.fillRect(radius*cos(a),radius*sin(a),2+z*4,2+z*4)
}}
if(!s&&p<10+air*5){
for(let j=0;j<12;j++){
let f=(p*.48+j*.17)%1,side=j%2?1:-1
g.save();g.translate(side*w*.41,h*.51);g.rotate(side*.38)
for(let i=0;i<55;i++){
let [x,y,z]=stars[j*55+i],u=(f+x*.46)%1
g.fillStyle='hsla('+(35+180*(j%3===0)+z*16)+',100%,72%,'+(1-u)+')'
g.fillRect(L*(x-.5)*u*.4,-h*(u*(1.35+y*.7)-1.12*u*u),2+z*2,8*(1-u))
}
g.restore()
}}
g.restore()
}

let stadiumBuffer,stadiumNode,stadiumGain,stadiumEnd
function initStadium(){
stadiumGain=ctx.createGain()
stadiumGain.gain.value=Number($('fireLevel').value)/100
stadiumGain.connect(bus)
let raw=atob($('stadium').textContent.trim())
ctx.decodeAudioData(Uint8Array.from(raw,x=>x.charCodeAt(0)).buffer).then(b=>{stadiumBuffer=b;syncStadium()}).catch(()=>{$('fireInfo').textContent='Fireworks audio unavailable'})
}
$('fireLevel').oninput=e=>{if(stadiumGain)stadiumGain.gain.setTargetAtTime(e.target.value/100,ctx.currentTime,.025)}
function syncStadium(){
let end=mock??target,until=(end-Date.now())/1000
if(stadiumNode&&(!armed||stadiumEnd!==end||Math.abs(stadiumNode.zero-ctx.currentTime-until)>.1)){
stadiumNode.stop();stadiumNode.disconnect();stadiumNode=null
}
if(!armed||!stadiumBuffer||ctx.state!=='running'||stadiumNode||until>5||until<=-58.5)return
let now=ctx.currentTime
stadiumEnd=end;stadiumNode=ctx.createBufferSource()
stadiumNode.buffer=stadiumBuffer;stadiumNode.zero=now+until
stadiumNode.connect(stadiumGain);stadiumNode.start(now+Math.max(0,until-1.5),Math.max(0,1.5-until))
}

let ctx,mix,source,bus,armed=false,anchor=null
const sound=$('sound')
let scoreBuffer,orchestra,level,analyser,duck,scoreEnd,loading,lowBeat=0,air=0
const bins=new Uint8Array(512)
function loadScore(){
if(loading||!ctx)return
loading=true
level=ctx.createGain();level.gain.value=Number($('musicLevel').value)/100
duck=ctx.createGain();analyser=ctx.createAnalyser();analyser.fftSize=1024;analyser.smoothingTimeConstant=.52;analyser.maxDecibels=-12
analyser.connect(duck);duck.connect(level);level.connect(bus)
let bytes=Uint8Array.from(atob($('theme').textContent.trim()),x=>x.charCodeAt(0))
ctx.decodeAudioData(bytes.buffer).then(b=>{scoreBuffer=b
for(let ch=0;ch<b.numberOfChannels;ch++){
let samples=b.getChannelData(ch)
for(let j=36;j<54;j++){
let start=Math.round((120+j*beatTime)*b.sampleRate)
for(let i=0;i<.44*b.sampleRate&&i+start<samples.length;i++){
let t=i/b.sampleRate,env=(j%4===0?.26:.14)*Math.exp(-9*t)*Math.min(1,t*1300)
samples[start+i]=Math.max(-1,Math.min(1,samples[start+i]+env*Math.sin(tau*(52*t+3*(1-Math.exp(-60*t))))))
}}}
syncScore()}).catch(()=>{$('musicInfo').textContent='Music decoding failed'})
}
$('musicLevel').oninput=e=>{if(level)level.gain.setTargetAtTime(e.target.value/100,ctx.currentTime,.025)}
function syncScore(){
let end=mock??target,remaining=(end-Date.now())/1000
if(orchestra&&(!armed||scoreEnd!==end||Math.abs(orchestra.zero-ctx.currentTime-remaining)>.12)){
orchestra.stop();orchestra.disconnect();orchestra=null
}
if(!armed||!scoreBuffer||ctx.state!=='running'||orchestra||remaining>124||remaining<=-30)return
scoreEnd=end
let now=ctx.currentTime,zero=now+remaining
orchestra=ctx.createBufferSource();orchestra.buffer=scoreBuffer;orchestra.connect(analyser);orchestra.zero=zero
let gain=duck.gain
gain.cancelScheduledValues(now);gain.setValueAtTime(1,now)
if(synth)for(let n of calls){
let at=zero-n,until=at+(n===0?2.25:n<=10?.56:1.75)
if(until<now)continue
gain.setValueAtTime(1,Math.max(now,at-.09))
gain.linearRampToValueAtTime(n===0?.64:.49,Math.max(now,at))
gain.setValueAtTime(n===0?.64:.49,until)
gain.linearRampToValueAtTime(1,until+.23)
}
orchestra.start(Math.max(now,zero-120),Math.max(0,120-remaining))
}
function musicFrame(left){
if(!orchestra||!armed||left>120||left< -30){lowBeat=air=0;return}
analyser.getByteFrequencyData(bins)
let bass=(bins[1]+bins[2]+bins[3])/765,hi=0
for(let i=60;i<160;i+=5)hi+=bins[i]/5100
lowBeat=bass**3;air=hi
}
function spectrum(left,L,H){
if(!orchestra||left>120||left< -30||!armed)return
g.save()
let strength=.28+.72*clamp((120-left)/120)
g.globalAlpha=strength*(left>0&&left<1?left:1)
for(let i=0;i<96;i++){
let a=i*PI/96,r=L*(.424+.026*lowBeat)
let f=bins[Math.floor(1+Math.pow(i/95,2)*185)]/255
for(let side of [-1,1]){
let x=side*sin(a),y=-cos(a),l=L*(.008+.11*f*f)
g.beginPath();g.moveTo(r*x,r*y);g.lineTo((r+l)*x,(r+l)*y)
g.lineWidth=1.6;g.strokeStyle='hsla('+(H+120*f)+',100%,79%,'+f*.78+')';g.stroke()
}}
g.restore()
}


function syncSound(){syncStadium();voices();syncScore();
let end=mock??target,now=Date.now()
if(source&&(!armed||anchor!==end||Math.abs((ctx.currentTime-source.zero)*1000-(now-end))>100)){
source.stop();source.disconnect();source=null
}
if(!armed||!mix||ctx.state!=='running'||source||end-now>14000||now-end>=6000)return
anchor=end
source=ctx.createBufferSource();source.buffer=mix;let fx=ctx.createGain();fx.gain.value=synth?.62:1;source.connect(fx);fx.connect(bus)
let offset=(Date.now()-end)/1000+10
source.zero=ctx.currentTime+10-offset
source.start(ctx.currentTime+Math.max(0,-offset),Math.max(0,offset))
}
sound.onclick=async()=>{
try{
if(!ctx){
ctx=new AudioContext()
bus=ctx.createGain();bus.gain.value=.66;let limiter=ctx.createDynamicsCompressor()
limiter.threshold.value=-8;limiter.knee.value=6;limiter.ratio.value=8;limiter.attack.value=.003;limiter.release.value=.2
bus.connect(limiter);limiter.connect(ctx.destination);initStadium()
let raw=atob($('pcm').textContent.trim())
mix=ctx.createBuffer(2,768000,48000)
for(let c=0;c<2;c++){
let a=mix.getChannelData(c)
for(let j=0;j<a.length;j++){
let b=4*j+2*c
a[j]=((raw.charCodeAt(b)+256*raw.charCodeAt(b+1))<<16>>16)/32768
}}
}
armed=!armed
if(armed){let ready=ctx.resume();voices();loadScore();await ready}
sound.textContent=armed?'Sound on':'Sound off'
sound.setAttribute('aria-pressed',String(armed))
syncSound()
}catch{armed=false;sound.textContent='Audio unavailable'}
}

let idleTimer
function wakeControls(){
 document.body.classList.remove('cinema')
 clearTimeout(idleTimer)
 idleTimer=setTimeout(()=>{
 if(!$('controls').open&&(mock!==null||document.fullscreenElement||Math.abs(target-Date.now())<125000))document.body.classList.add('cinema')
 },3600)
}
for(let event of ['pointermove','pointerdown','keydown','focusin','fullscreenchange','change'])document.addEventListener(event,wakeControls,{passive:true})
$('controls').addEventListener('toggle',wakeControls)
wakeControls()

// The browser unlocks audio only in response to a gesture.
for(const [action,id] of ['fullShow','midnight','demo','encore','goldPreview'].entries()){
  $(id).onclick=async()=>{
    $('controls').open=false;
    const offset=showPlan.preview_offset(action);
    if(!armed){
      mock=Date.now()+(id==='demo'?11000:125000);
      await sound.onclick();
    }
    if(id==='midnight'&&!attempted){
      attempted=true;
      try{painter=makeYear()}catch{}
    }
    sel.value=String(Math.max(0,-offset/1000));
    sel.onchange();
    mock=Date.now()-offset;
    syncSound();
    wakeControls();
  };
}
setInterval(syncSound,200)
sel.addEventListener('change',syncSound)
$('live').addEventListener('click',syncSound)
