// Shared Three.js render passes. No per-frame pixel or position readback.
function createPipeline() {
  const textures = new Map(), simulations = new Map();
  const fullscreen = new THREE.PlaneGeometry(2,2);
  const quad = new THREE.Mesh(fullscreen);
  quad.material.dispose();
  quad.frustumCulled = false;
  const ortho = new THREE.OrthographicCamera(-1,1,1,-1,0,1);
  const texel = new THREE.Vector2();
  let water, glow;
  const clamp = THREE.MathUtils.clamp;
  const capable = () => !!renderer && !renderer.getContext().isContextLost();
  const floats = () => capable() && renderer.extensions.has('EXT_color_buffer_float');
  const target = (w,h,depth=false,type=THREE.UnsignedByteType) =>
    new THREE.WebGLRenderTarget(w,h,{depthBuffer:depth,type,generateMipmaps:false});
  const uniforms = values => Object.fromEntries(Object.entries(values).map(([name,value])=>[name,{value}]));
  function pass(fragmentShader, values) {
    return new THREE.ShaderMaterial({
      uniforms:uniforms(values),depthTest:false,depthWrite:false,blending:THREE.NoBlending,
      vertexShader:'varying vec2 st; void main(){st=uv; gl_Position=vec4(position.xy,0.,1.);}',
      fragmentShader:'varying vec2 st;\n'+fragmentShader
    });
  }
  function draw(material,dest) {
    const prev=renderer.getRenderTarget();
    try {
      renderer.setRenderTarget(dest);
      quad.material=material;
      renderer.render(quad,ortho);
    } finally {renderer.setRenderTarget(prev)}
  }

  // A material borrows the named texture. Replacement rebinds every live borrower.
  const empty=new THREE.DataTexture(new Uint8Array([255,255,255,255]),1,1);
  empty.needsUpdate=true;
  function bind(name) {
    for(const obj of objects.values()) {
      if(obj.material.userData.textureName===name)
        obj.material.uniforms.imageMap.value=textures.get(name)?.texture || empty;
    }
    dirty=true;
  }
  function drop(name) {
    const old=textures.get(name);
    if(!old)return;
    textures.delete(name);
    bind(name);
    old.dispose();
  }
  function replaceMaterial(obj,material) {
    obj.material.dispose();
    obj.material=material;
  }
  function bake(id,body,w,h,t,amount) {
    if(!capable())return;
    const width=clamp(Number(w),1,2048),height=clamp(Number(h),1,2048);
    const out=target(width,height);
    out.texture.wrapS=out.texture.wrapT=THREE.RepeatWrapping;
    const shader=pass(`
      uniform float timeValue,control;
      vec4 compute(vec2 uv,float seconds,float amount){${body}}
      void main(){gl_FragColor=compute(st,timeValue,control);}
    `,{timeValue:t,control:amount});
    const render=()=>draw(shader,out);
    render();
    drop(id);
    textures.set(id,{texture:out.texture,restore:render,dispose(){out.dispose();shader.dispose()}});
    bind(id);
  }
  function texture(id,src) {
    if(src.length>24000000 || !/^data:image\/(png|jpeg|webp);base64,[A-Za-z0-9+/=]+$/.test(src)){
      console.warn("Expected embedded PNG, JPEG or WebP data",id);return;
    }
    const image=new Image();
    const ticket={dispose(){image.onload=image.onerror=null;ticket.texture?.dispose()}};
    image.onload=()=>{
      if(image.width>4096 || image.height>4096){image.onerror();return}
      const map=new THREE.Texture(image);
      map.colorSpace=THREE.SRGBColorSpace;
      map.wrapS=map.wrapT=THREE.RepeatWrapping;
      map.needsUpdate=true;
      ticket.texture=map;
      bind(id);
    };
    image.onerror=()=>{drop(id);console.warn("Texture decode or size error",id)};
    drop(id);
    textures.set(id,ticket);
    image.src=src;
  }
  function paint(id,body,name) {
    edit(id,obj=>{
      if(!obj.isMesh || obj===water?.mesh)return console.warn('Expected regular mesh',id);
      const material=new THREE.ShaderMaterial({
        uniforms:uniforms({imageMap:textures.get(name)?.texture||empty,t:0,burst:0,tile:new THREE.Vector2(1,1)}),
        transparent:true, side:THREE.DoubleSide,
        vertexShader:`varying vec2 st;
          void main(){st=uv;gl_Position=projectionMatrix*modelViewMatrix*vec4(position,1.);}`,
        fragmentShader:`varying vec2 st;
          uniform sampler2D imageMap;
          uniform vec2 tile;
          uniform float t,burst;
          vec4 compute(vec2 uv,float seconds,float amount,vec4 prior){${body}}
          void main(){
            gl_FragColor=compute(st,t,burst,texture2D(imageMap,st*tile));
            #include <colorspace_fragment>
          }`
      });
      material.userData.textureName=name;
      replaceMaterial(obj,material);
    });
  }

  // One RGBA32F texel per particle. Read and write targets never alias.
  function simulate(id,body) {
    if(!floats())return console.warn("Float simulation targets unavailable");
    edit(id,obj=>{
      if(!obj.isPoints)return console.warn("Expected particle field",id);
      simulations.get(id)?.dispose();
      const pos=obj.geometry.attributes.position;
      const n=Math.ceil(Math.sqrt(pos.count));
      const data=new Float32Array(n*n*4);
      for(let i=0;i<pos.count;i++){
        data[4*i]=2*pos.getX(i)-1;
        data[4*i+1]=2*pos.getY(i)-1;
        data[4*i+2]=2*pos.getZ(i)-1;
        data[4*i+3]=pos.getY(i);
      }
      const seed=new THREE.DataTexture(data,n,n,THREE.RGBAFormat,THREE.FloatType);
      seed.needsUpdate=true;
      const pair=[0,1].map(()=>{
        const rt=target(n,n,false,THREE.FloatType);
        rt.texture.minFilter=rt.texture.magFilter=THREE.NearestFilter;
        return rt;
      });
      const kernel=pass(`
        uniform sampler2D previous;
        uniform float delta,control;
        vec4 compute(vec2 uv,float seconds,float amount,vec4 prior){${body}}
        void main(){
          gl_FragColor=compute(st,delta,control,texelFetch(previous,ivec2(gl_FragCoord.xy),0));
        }
      `,{previous:seed,delta:0,control:0});
      const mat=obj.material;
      mat.uniforms.positions={value:seed};
      mat.vertexShader=`
        uniform sampler2D positions;
        uniform float size;
        varying float energy;
        void main(){
          int n=textureSize(positions,0).x;
          vec4 state=texelFetch(positions,ivec2(gl_VertexID%n,gl_VertexID/n),0);
          vec4 eye=modelViewMatrix*vec4(state.xyz,1.0);
          gl_Position=projectionMatrix*eye;
          gl_PointSize=clamp(size*(0.28+position.z)*6.0/max(0.2,-eye.z),1.0,32.0);
          energy=clamp(state.w,0.,1.);
        }`;
      mat.needsUpdate=true;
      let next=0;
      simulations.set(id,{
        reset(){mat.uniforms.positions.value=seed;next=0;dirty=true},
        step(dt,amount){
          if(!capable())return;
          kernel.uniforms.previous.value=mat.uniforms.positions.value;
          kernel.uniforms.delta.value=dt;
          kernel.uniforms.control.value=amount;
          draw(kernel,pair[next]);
          mat.uniforms.positions.value=pair[next].texture;
          next=1-next;dirty=true;
        },
        dispose(){
          simulations.delete(id);
          seed.dispose();kernel.dispose();pair.forEach(rt=>rt.dispose());
          delete mat.uniforms.positions;
        }
      });
    });
  }
  // Render the scene through a mirrored camera with an oblique near plane.
  function surface(id,height,extent,color) {
    if(!capable())return;
    if(water)remove(water.id);
    remove(id);
    const reflection=target(1,1,true);
    const mirror=new THREE.PerspectiveCamera();
    const matrix=new THREE.Matrix4();
    const material=new THREE.ShaderMaterial({
      uniforms:uniforms({reflection:reflection.texture,projector:matrix,deep:new THREE.Color(color),t:0,burst:1}),
      vertexShader:`
        uniform mat4 projector;
        varying vec4 projected;
        varying vec3 world;
        void main(){
          vec4 point=modelMatrix*vec4(position,1.);
          world=point.xyz;
          projected=projector*point;
          gl_Position=projectionMatrix*viewMatrix*point;
        }`,
      fragmentShader:`
        uniform sampler2D reflection;
        uniform vec3 deep;
        uniform float t,burst;
        varying vec4 projected;
        varying vec3 world;
        void main(){
          vec2 p=world.xz;
          float a=sin(p.y*33.+t*2.1+1.7*sin(3.2*p.x+t));
          float b=sin(p.y*56.-t*3.+sin(6.*p.x-t));
          float c=sin(p.y*9.4+t+0.8*sin(p.x*1.7));
          vec2 normalXZ=vec2(0.10*sin(p.x*4.2+t*0.9+2.*c)+0.06*b,0.27*a+0.15*b+0.36*c);
          vec2 coord=0.5+0.5*projected.xy/max(projected.w,0.001);
          coord+=normalXZ*0.035*burst;
          vec4 sky=texture2D(reflection,clamp(coord,0.001,0.999));
          vec3 dir=normalize(cameraPosition-world);
          float fresnel=pow(1.-clamp(dir.y,0.,1.),3.);
          vec3 tint=deep*(0.78+0.11*burst*(a+b+c));
          gl_FragColor=vec4(tint+sky.rgb*(0.47+0.46*fresnel),1.);
          #include <colorspace_fragment>
        }`
    });
    const side=clamp(extent,0.1,2000);
    const mesh=new THREE.Mesh(new THREE.PlaneGeometry(side,side),material);
    mesh.userData.water=true;
    mesh.rotation.x=-Math.PI/2;
    mesh.position.y=height;
    mesh.userData.velocity=new THREE.Vector3();
    scene.add(mesh);objects.set(id,mesh);
    const normal=new THREE.Vector3(0,1,0);
    const forward=new THREE.Vector3(), plane=new THREE.Plane();
    const q=new THREE.Vector4(), clip=new THREE.Vector4();
    water={id,mesh,dispose(){reflection.dispose();water=null},render(){
      const y=mesh.position.y;
      if(camera.position.y<=y)return;
      renderer.getDrawingBufferSize(texel);
      reflection.setSize(Math.max(1,Math.floor(texel.x/2)),Math.max(1,Math.floor(texel.y/2)));
      camera.updateMatrixWorld();
      mirror.position.copy(camera.position);
      mirror.position.y=2*y-camera.position.y;
      camera.getWorldDirection(forward).reflect(normal).add(mirror.position);
      mirror.up.set(0,1,0).applyQuaternion(camera.quaternion).reflect(normal);
      mirror.lookAt(forward);
      mirror.updateMatrixWorld();
      const proj=mirror.projectionMatrix.copy(camera.projectionMatrix);
      plane.set(normal,-y).applyMatrix4(mirror.matrixWorldInverse);
      clip.set(plane.normal.x,plane.normal.y,plane.normal.z,plane.constant);
      const e=proj.elements;
      q.set((Math.sign(clip.x)+e[8])/e[0],(Math.sign(clip.y)+e[9])/e[5],-1,(1+e[10])/e[14]);
      const dot=clip.dot(q);
      if(Math.abs(dot)<1e-7)return;
      clip.multiplyScalar(2/dot);
      e[2]=clip.x;e[6]=clip.y;e[10]=clip.z+1;e[14]=clip.w;
      mirror.projectionMatrixInverse.copy(proj).invert();
      matrix.multiplyMatrices(proj,mirror.matrixWorldInverse);
      mesh.visible=false;
      const prev=renderer.getRenderTarget();
      try{
        renderer.setRenderTarget(reflection);
        renderer.render(scene,mirror);
      }finally{mesh.visible=true;renderer.setRenderTarget(prev)}
    }};
    dirty=true;
  }

  function bloom(strength,threshold,radius){
    dirty=true;
    if(strength<=0){glow?.dispose();return}
    if(!capable())return;
    if(!glow){
      const type=floats()?THREE.HalfFloatType:THREE.UnsignedByteType;
      const full=target(1,1,true,type), ping=target(1,1,false,type), pong=target(1,1,false,type);
      const bright=pass(`
        uniform sampler2D source;
        uniform float threshold;
        void main(){
          vec3 v=texture2D(source,st).rgb;
          float light=max(v.r,max(v.g,v.b));
          gl_FragColor=vec4(v*smoothstep(threshold,threshold+0.16,light),1.0);
        }`,{source:full.texture,threshold:0});
      const blur=pass(`
        uniform sampler2D source;
        uniform vec2 axis;
        void main(){
          vec3 c=texture2D(source,st).rgb*0.227027;
          c+=0.316216*(texture2D(source,st+axis*1.384615).rgb+texture2D(source,st-axis*1.384615).rgb);
          c+=0.070270*(texture2D(source,st+axis*3.230769).rgb+texture2D(source,st-axis*3.230769).rgb);
          gl_FragColor=vec4(c,1.);
        }`,{source:null,axis:new THREE.Vector2()});
      const mixPass=pass(`
        uniform sampler2D source,halo;
        uniform float strength;
        void main(){
          vec4 base=texture2D(source,st);
          vec3 c=base.rgb+texture2D(halo,st).rgb*strength;
          gl_FragColor=vec4(c,max(base.a,clamp(max(c.r,max(c.g,c.b)),0.0,1.0)));
          #include <tonemapping_fragment>
          #include <colorspace_fragment>
        }`,{source:full.texture,halo:ping.texture,strength:1});
      glow={
        dispose(){
          for(const resource of [full,ping,pong,bright,blur,mixPass])resource.dispose();
          glow=null;
        },
        update(gain,cut,width){
          mixPass.uniforms.strength.value=clamp(gain,0,8);
          bright.uniforms.threshold.value=clamp(cut,0,16);
          this.width=clamp(width,0.1,8);
        },
        render(){
          renderer.getDrawingBufferSize(texel);
          const w=Math.max(1,Math.floor(texel.x/2)),h=Math.max(1,Math.floor(texel.y/2));
          full.setSize(texel.x,texel.y);ping.setSize(w,h);pong.setSize(w,h);
          const prev=renderer.getRenderTarget();
          try{
            renderer.setRenderTarget(full);
            renderer.render(scene,camera);
          }finally{renderer.setRenderTarget(prev)}
          draw(bright,ping);
          for(const spread of [this.width,2*this.width]){
            blur.uniforms.source.value=ping.texture;
            blur.uniforms.axis.value.set(spread/w,0);
            draw(blur,pong);
            blur.uniforms.source.value=pong.texture;
            blur.uniforms.axis.value.set(0,spread/h);
            draw(blur,ping);
          }
          draw(mixPass,null);
        }
      };
    }
    glow.update(strength,threshold,radius);
  }
  Object.assign(api,{
    dyro_three_bloom:bloom,dyro_three_water:surface,
    dyro_three_texture:texture,dyro_three_texture_ready:id=>!!textures.get(id)?.texture,
    dyro_three_bake:bake,dyro_three_paint:paint,dyro_three_drop_texture:drop,
    dyro_three_tile:(id,x,y)=>edit(id,m=>m.material.uniforms?.tile?.value.set(x,y)),
    dyro_three_simulation_supported:floats,dyro_three_simulate:simulate,
    dyro_three_step:(id,dt,amount)=>simulations.get(id)?.step(dt,amount),
    dyro_three_reset:id=>simulations.get(id)?.reset()
  });
  return {
    render(){
      if(!capable())return;
      water?.render();
      if(glow)glow.render();else renderer.render(scene,camera);
    },
    restore(){
      for(const sim of simulations.values())sim.reset();
      for(const map of textures.values())map.restore?.();
      dirty=true;
    },
    releaseObject(id){
      if(water?.id===id)water.dispose();
      simulations.get(id)?.dispose();
    },
    stopSimulation(id){simulations.get(id)?.dispose()},
    dispose(){
      glow?.dispose();
      for(const name of textures.keys())drop(name);
      fullscreen.dispose();empty.dispose();
    }
  };
}
