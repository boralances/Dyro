import * as THREE from "./three.module.min.js";

const api = globalThis.dyroMedia ??= {};
const canvas = document.getElementById("dyro-stage");
const scene = new THREE.Scene();
const camera = new THREE.PerspectiveCamera(38, 1, 0.05, 1000);
const group = new THREE.Group();
const objects = new Map();
const pipeline = createPipeline();

const motion = matchMedia("(prefers-reduced-motion: reduce)");
let renderer, dirty = true, paused = motion.matches;
const shapes = {
  plane: () => new THREE.PlaneGeometry(2,2),
  box: () => new THREE.BoxGeometry(1.5, 1.5, 1.5),
  sphere: () => new THREE.SphereGeometry(1, 48, 32),
  crystal: () => new THREE.IcosahedronGeometry(1.2, 0),
  torus: () => new THREE.TorusGeometry(1, 0.18, 24, 100),
  knot: () => new THREE.TorusKnotGeometry(0.84, 0.27, 200, 32),
  cone: () => new THREE.ConeGeometry(0.9, 1.8, 32)
};
function light(color, intensity, x, y, z) {
  const lamp = new THREE.DirectionalLight(color, intensity);
  lamp.position.set(x, y, z);
  scene.add(lamp);
}
function resize() {
  const w = Math.max(1, canvas.clientWidth), h = Math.max(1, canvas.clientHeight);
  renderer.setPixelRatio(Math.min(devicePixelRatio, 2));
  renderer.setSize(w, h, false);
  camera.aspect = w / h;
  camera.updateProjectionMatrix();
  dirty = true;
}
function frame(elapsed, dt) {
  if (document.hidden) return;

  if (!paused) for (const {rotation, userData: {velocity}} of objects.values()) {
    if (!velocity.lengthSq()) continue;
    rotation.x += velocity.x * dt;
    rotation.y += velocity.y * dt;
    rotation.z += velocity.z * dt;
    dirty = true;
  }
  if (dirty) pipeline.render();
  dirty = false;
}
function remove(id) {
  const item = objects.get(id);
  if (!item) return;
  pipeline.releaseObject(id);
  item.removeFromParent();
  item.geometry.dispose();
  item.material.dispose();
  objects.delete(id);
  dirty = true;
}
function edit(id, change) {
  const item = objects.get(id);
  if (!item) return console.warn("Unknown Dyro mesh", id);
  change(item);
  dirty = true;
}
// Particle memory stays on the GPU. A seek updates two uniforms for the whole draw.
function field(count, seed, color, size) {
  let state = Number(BigInt.asUintN(32,seed));
  const n = Math.min(200000, Math.max(1, Number(count)));
  const coords = new Float32Array(n * 3);
  for (let i=0; i<coords.length; i++) {
    state = (Math.imul(state,1664525) + 1013904223) >>> 0;
    coords[i] = state / 4294967296;
  }
  const geometry = new THREE.BufferGeometry();
  geometry.setAttribute('position',new THREE.BufferAttribute(coords,3));
  const material = new THREE.ShaderMaterial({
    blending:THREE.AdditiveBlending, transparent:true, depthWrite:false,
    uniforms:{t:{value:0},burst:{value:0},tint:{value:new THREE.Color(color)},size:{value:THREE.MathUtils.clamp(size,0.1,24)}},
    vertexShader:`
      uniform float t, burst, size;
      varying float energy;
      void main(){
        float ring = floor(position.z * 5.0);
        float a = position.x * 6.2831853 + t * (0.17 + ring * 0.024);
        float r = 1.12 + ring * 0.20 + (position.y-0.5)*0.10;
        float wave = sin(3.0*a + t*0.67 + ring*1.2);
        vec3 p = vec3(r*cos(a),r*sin(a),wave*0.39 + 0.24*cos(7.0*a - t));
        p.xy *= 1.0 + 0.14*wave + burst*(0.1 + position.y*1.6);
        p.z += burst*3.0*(position.z-0.5);
        vec4 eye = modelViewMatrix * vec4(p,1.0);
        gl_Position = projectionMatrix * eye;
        gl_PointSize = clamp(size*(0.25+position.y)*6.0/max(0.2,-eye.z),1.0,32.0);
        energy = 0.33+0.27*sin(position.z*332.0 + t*2.4);
      }`,
    fragmentShader:`
      uniform vec3 tint;
      varying float energy;
      void main(){
        float falloff = max(0.0, 1.0 - 2.0*length(gl_PointCoord-0.5));
        gl_FragColor = vec4(tint, energy*falloff*falloff);
      }`
  });
  const points=new THREE.Points(geometry,material);
  points.frustumCulled=false;
  points.userData.velocity=new THREE.Vector3();
  return points;
}
const aim = new THREE.Vector3();
let roll = 0;
function orient() {
  camera.lookAt(aim);
  camera.rotateZ(roll);
  dirty=true;
}
Object.assign(api, {
  dyro_three_available:()=>!!renderer && !renderer.getContext().isContextLost(),
  dyro_three_lens(fov,angle){
    roll=angle;
    camera.fov=THREE.MathUtils.clamp(fov,10,130);
    camera.updateProjectionMatrix();
    orient();
  },
  dyro_three_look_at(x,y,z){aim.set(x,y,z); orient();},
  dyro_three_material(id,metal,rough,glow){
    edit(id,m=>{
      if(!m.material.isMeshStandardMaterial)return console.warn("Expected standard material",id);
      m.material.metalness=THREE.MathUtils.clamp(metal,0,1);
      m.material.roughness=THREE.MathUtils.clamp(rough,0,1);
      m.material.emissive.copy(m.material.color);
      m.material.emissiveIntensity=THREE.MathUtils.clamp(glow,0,8);
    });
  },
  dyro_three_particles(id,count,seed,color,size){
    remove(id);
    const points=field(count,seed,color,size);
    group.add(points); objects.set(id,points);dirty=true;
  },
  dyro_three_trajectory(id,x,y,z){
    edit(id,m=>{
      if(!m.isPoints)return console.warn("Expected particle field",id);
      pipeline.stopSimulation(id);
      m.material.vertexShader=`
        uniform float t, burst, size;
        varying float energy;
        float dx(vec2 uv,float seconds,float amount){${x}}
        float dy(vec2 uv,float seconds,float amount){${y}}
        float dz(vec2 uv,float seconds,float amount){${z}}
        void main(){
          vec2 seed=position.xy;
          vec3 p=vec3(dx(seed,t,burst),dy(seed,t,burst),dz(seed,t,burst));
          vec4 eye=modelViewMatrix*vec4(p,1.0);
          gl_Position=projectionMatrix*eye;
          gl_PointSize=clamp(size*(0.25+position.z)*6.0/max(0.2,-eye.z),1.0,32.0);
          energy=0.31+0.24*sin(124.0*position.z+t*1.6);
        }`;
      m.material.needsUpdate=true;
    });
  },
  dyro_three_sample(id,time,amount){
    edit(id,m=>{
      const u=m.material.uniforms;
      if(!u?.burst)return console.warn("Expected particle or shader material",id);
      u.t.value=time;
      u.burst.value=amount;
    });
  },
  dyro_three_shade(id,body,low,high){
    edit(id,m=>{
      if(!m.isMesh || m.userData.water)return console.warn("Expected mesh",id);
      const material = new THREE.ShaderMaterial({
        uniforms:{t:{value:0},burst:{value:0},lo:{value:new THREE.Color(low)},hi:{value:new THREE.Color(high)}},
        vertexShader:`
          varying vec2 coords;
          void main(){
            coords=uv;
            gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.0);
          }`,
        fragmentShader:`
          varying vec2 coords;
          uniform float t,burst;
          uniform vec3 lo,hi;
          float dyroShade(vec2 uv,float seconds,float amount){
            ${body}
          }
          void main(){
            float f = clamp(dyroShade(coords,t,burst),0.0,1.0);
            gl_FragColor=vec4(mix(lo,hi,f),1.0);
            #include <colorspace_fragment>
          }`
      });
      material.wireframe=m.material.wireframe;
      m.material.dispose();
      m.material=material;
    });
  },
  dyro_three_mesh(id, shape, color, size) {
    if (!Object.hasOwn(shapes, shape)) return console.warn("Unknown Dyro shape", shape);
    remove(id);
    const item = new THREE.Mesh(shapes[shape](), new THREE.MeshStandardMaterial({
      color, metalness: 0.34, roughness: 0.32, flatShading: shape === "crystal"
    }));
    item.scale.setScalar(Math.max(0.001, size));
    item.userData.velocity = new THREE.Vector3();
    group.add(item);
    objects.set(id, item);
    dirty = true;
  },
  dyro_three_scale: (id,x,y,z) => edit(id, m => m.scale.set(x,y,z)),
  dyro_three_position: (id,x,y,z) => edit(id, m => m.position.set(x,y,z)),
  dyro_three_rotation: (id,x,y,z) => edit(id, m => m.rotation.set(x,y,z)),
  dyro_three_spin: (id,x,y,z) => edit(id, m => m.userData.velocity.set(x,y,z)),
  dyro_three_wireframe: (id,enabled) => edit(id, m => { m.material.wireframe = enabled; }),
  dyro_three_remove: remove,
  dyro_three_clear() { for (const id of objects.keys()) remove(id); },
  dyro_three_pause(value) { paused = value; },
  dyro_three_camera(x,y,z) {
    camera.position.set(x,y,z);
    orient();
    dirty = true;
  }
});
try {
  renderer = new THREE.WebGLRenderer({canvas, antialias:true, alpha:true});
} catch (error) {
  const message = document.createElement("p");
  message.textContent = "3D preview requires WebGL 2. Check browser graphics settings.";
  canvas.replaceWith(message);
  console.warn(error);
}
if (renderer) {
  scene.add(group, new THREE.HemisphereLight(0xfffaff, 0x5360aa, 1.55));
  light(0xffffff, 3.1, -3, 4, 5);
  light(0x9784ff, 4.4, 3, 1, -3);
  light(0x58fddb, 1.5, -2, -2, 1);
  api.dyro_three_camera(0,0,6);
  renderer.toneMapping = THREE.ACESFilmicToneMapping;
  resize();
  const observer = new ResizeObserver(resize);
  observer.observe(canvas);
  canvas.addEventListener("pointerdown", e => canvas.setPointerCapture(e.pointerId));
  canvas.addEventListener("pointermove", e => {
    if (!canvas.hasPointerCapture(e.pointerId)) return;
    group.rotation.y += e.movementX * 0.009;
    group.rotation.x += e.movementY * 0.009;
    dirty = true;
  });
  canvas.addEventListener("wheel", e => {
    e.preventDefault();
    camera.zoom = THREE.MathUtils.clamp(camera.zoom * Math.exp(-e.deltaY*0.001), 0.35, 3);
    camera.updateProjectionMatrix();
    dirty = true;
  }, {passive:false});
  canvas.addEventListener("dblclick", () => {
    group.rotation.set(0,0,0);
    camera.zoom = 1;
    camera.updateProjectionMatrix();
    dirty = true;
  });
  canvas.addEventListener("webglcontextrestored", pipeline.restore);
  globalThis.dyroDraw = frame;
  globalThis.dyroRelease = () => {
    observer.disconnect();
    for (const id of objects.keys()) remove(id);
    canvas.removeEventListener("webglcontextrestored", pipeline.restore);
    pipeline.dispose();
    renderer.dispose();
    delete globalThis.dyroDraw;
    delete globalThis.dyroRelease;
  };
}
