import * as THREE from 'three';
import { OrbitControls } from 'three/addons/controls/OrbitControls.js';
import { RoomEnvironment } from 'three/addons/environments/RoomEnvironment.js';
import { EffectComposer } from 'three/addons/postprocessing/EffectComposer.js';
import { RenderPass } from 'three/addons/postprocessing/RenderPass.js';
import { SSAOPass } from 'three/addons/postprocessing/SSAOPass.js';
import { OutputPass } from 'three/addons/postprocessing/OutputPass.js';
const cache=new Map();
const reduced=()=>matchMedia('(prefers-reduced-motion: reduce)').matches;
export function stage(host, part, {hero=false, intro=false, ao=false, staticCamera=false}={}) {
 let dead=false,raf,resize,visibility,renderer,composer,controls,environment,geometry,wireGeometry,edgesGeometry,material,wireMaterial,edgeMaterial,floorGeometry,floorMaterial,scene,shadowLight;
 let visible=true,wire=false,section=false,rotate=!reduced()&&!staticCamera,progress=1,loaded=false,elapsed=0;
 let mesh,wireMesh,edges,clip,aoPass,last=0;
 const api={
  wire(value){wire=value;},section(value){section=value;},rotate(value){rotate=value;},
  progress(value){progress=Math.max(0,Math.min(1,value));},
  reset(){if(controls){controls.object.position.set(hero?3.25:3.8,-4.4,hero?3.4:3.4);if(staticCamera)controls.object.position.multiplyScalar(.84);if(hero&&part.meshFile&&part.id!=="blisk")controls.object.position.multiplyScalar(1.18);controls.target.set(0,0,0);controls.update();}},
  dispose(){dead=true;cancelAnimationFrame(raf);resize?.disconnect();visibility?.disconnect();controls?.dispose();aoPass?.dispose();composer?.dispose();environment?.dispose();geometry?.dispose();wireGeometry?.dispose();edgesGeometry?.dispose();material?.dispose();wireMaterial?.dispose();edgeMaterial?.dispose();floorGeometry?.dispose();floorMaterial?.dispose();shadowLight?.shadow.map?.dispose();renderer?.dispose();renderer?.forceContextLoss();},
  ready:null,
 };
 api.ready=(async()=>{
 try{
 if(!cache.has(part.id))cache.set(part.id,fetch(`${import.meta.env.BASE_URL}meshes/${part.meshFile||part.id+".json"}`).then(r=>{if(!r.ok)throw Error('Mesh unavailable');return part.meshFile?.endsWith('.gz')&&!r.headers.get('content-encoding')?new Response(r.body.pipeThrough(new DecompressionStream('gzip'))).json():r.json();}));
 const data=await cache.get(part.id);if(dead)return;
 renderer=new THREE.WebGLRenderer({antialias:true,alpha:false,powerPreference:'high-performance'});
 renderer.setPixelRatio(Math.min(devicePixelRatio,hero?1.35:1.15));renderer.setClearColor('#080a0b');renderer.toneMapping=THREE.ACESFilmicToneMapping;renderer.toneMappingExposure=.95;renderer.localClippingEnabled=true;renderer.shadowMap.enabled=true;renderer.shadowMap.type=THREE.PCFSoftShadowMap;
 renderer.domElement.setAttribute('aria-label',`${part.name}: interactive precomputed kernel mesh`);host.replaceChildren(renderer.domElement);
 scene=new THREE.Scene();scene.background=new THREE.Color('#080a0b');scene.fog=new THREE.Fog('#080a0b',7,15);
 const camera=new THREE.PerspectiveCamera(hero?32:34,1,.1,30);camera.up.set(0,0,1);
 const pmrem=new THREE.PMREMGenerator(renderer),room=new RoomEnvironment();environment=pmrem.fromScene(room,.04);scene.environment=environment.texture;room.dispose();pmrem.dispose();scene.environmentIntensity=.8;
 const p=[],n=[];data.triangles.forEach((tri,i)=>tri.forEach((v,j)=>{p.push(...data.points[v]);n.push(...data.normals[i][j]);}));
 geometry=new THREE.BufferGeometry();geometry.setAttribute('position',new THREE.Float32BufferAttribute(p,3));geometry.setAttribute('normal',new THREE.Float32BufferAttribute(n,3));geometry.computeBoundingBox();
 const center=geometry.boundingBox.getCenter(new THREE.Vector3()),size=geometry.boundingBox.getSize(new THREE.Vector3());geometry.translate(-center.x,-center.y,-center.z);const scale=3/Math.max(size.x,size.y,size.z);geometry.scale(scale,scale,scale);geometry.computeBoundingBox();
 clip=new THREE.Plane(new THREE.Vector3(-1,0,0),3);
 material=new THREE.MeshPhysicalMaterial({color:'#aeb7b6',metalness:1,roughness:.2,clearcoat:.18,clearcoatRoughness:.25,side:THREE.DoubleSide,clippingPlanes:[clip]});
 mesh=new THREE.Mesh(geometry,material);mesh.castShadow=true;mesh.receiveShadow=true;scene.add(mesh);
 edgesGeometry=new THREE.EdgesGeometry(geometry,26);edgeMaterial=new THREE.LineBasicMaterial({color:'#cbe39d',transparent:true,opacity:.16,clippingPlanes:[clip]});edges=new THREE.LineSegments(edgesGeometry,edgeMaterial);scene.add(edges);
 wireGeometry=new THREE.WireframeGeometry(geometry);wireMaterial=new THREE.LineBasicMaterial({color:'#d4fb55',transparent:true,opacity:.45,clippingPlanes:[clip]});wireMesh=new THREE.LineSegments(wireGeometry,wireMaterial);scene.add(wireMesh);
 floorGeometry=new THREE.PlaneGeometry(200,200);floorMaterial=new THREE.MeshPhysicalMaterial({color:'#010201',metalness:0,roughness:1,envMapIntensity:0,specularIntensity:0});const floor=new THREE.Mesh(floorGeometry,floorMaterial);floor.position.z=geometry.boundingBox.min.z-.3;floor.receiveShadow=true;scene.add(floor);
 scene.add(new THREE.HemisphereLight('#c9e1f0','#252b1c',.6));
 shadowLight=new THREE.DirectionalLight('#f5f9ef',4.2);shadowLight.position.set(2,-3,7);shadowLight.castShadow=true;shadowLight.shadow.mapSize.set(1024,1024);shadowLight.shadow.camera.left=-4;shadowLight.shadow.camera.right=4;shadowLight.shadow.camera.top=4;shadowLight.shadow.camera.bottom=-4;shadowLight.shadow.bias=-.0003;shadowLight.shadow.normalBias=.015;shadowLight.shadow.radius=4;scene.add(shadowLight);
 const rim=new THREE.DirectionalLight('#d4fb55',2.4);rim.position.set(-4,2,3);scene.add(rim);const fill=new THREE.DirectionalLight('#b7d8f3',1.7);fill.position.set(3,4,1);scene.add(fill);
 controls=new OrbitControls(camera,renderer.domElement);controls.enableDamping=true;controls.enableZoom=!hero;controls.enablePan=false;controls.autoRotateSpeed=.35;controls.minDistance=3;controls.maxDistance=11;api.reset();
 if(ao&&innerWidth>800){composer=new EffectComposer(renderer);composer.addPass(new RenderPass(scene,camera));aoPass=new SSAOPass(scene,camera,host.clientWidth,host.clientHeight,8);aoPass.kernelRadius=.075;aoPass.minDistance=.0003;aoPass.maxDistance=.06;composer.addPass(aoPass);composer.addPass(new OutputPass());}
 resize=new ResizeObserver(()=>{if(dead)return;const w=host.clientWidth,h=host.clientHeight;renderer.setSize(w,h);composer?.setSize(w,h);camera.aspect=w/h;camera.updateProjectionMatrix();});resize.observe(host);
 visibility=new IntersectionObserver(entries=>{visible=entries[0].isIntersecting;},{rootMargin:'100px'});visibility.observe(host);
 let clipPosition=3;
 const draw=now=>{if(dead)return;raf=requestAnimationFrame(draw);if(now-last<32)return;const dt=Math.min((now-last)/1000,1);last=now;if(!visible)return;elapsed+=dt;
 controls.autoRotate=rotate;controls.update();
 const reveal=intro&&!reduced()?Math.min(1,Math.max(0,(elapsed-.5)/2.2)):1;
 material.transparent=wire||reveal<1;material.opacity=wire?.08:reveal;wireMesh.visible=wire||reveal<1;wireMaterial.opacity=wire?.36:(1-reveal)*.55;edges.visible=progress===1;
 clipPosition=THREE.MathUtils.lerp(clipPosition,section?0.05:3,reduced()?1:.055);clip.constant=clipPosition;
 geometry.setDrawRange(0,Math.floor(data.triangles.length*progress)*3);wireMesh.visible=progress===1&&wireMesh.visible;
 if(hero&&!reduced()){const y=Math.min(1,Math.max(0,scrollY/(innerHeight*.9)));mesh.rotation.z=y*.35;edges.rotation.z=y*.35;wireMesh.rotation.z=y*.35;}
 composer?composer.render():renderer.render(scene,camera);
 if(!loaded){loaded=true;host.dataset.ready='true';}
 };raf=requestAnimationFrame(draw);
 }catch(error){if(!dead){host.innerHTML='<p class="stage-error">Enable WebGL to explore the model. Recorded measurements remain available below.</p>';host.dataset.error='true';}console.error(error);}
 })();return api;
}
