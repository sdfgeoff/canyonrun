// Decode palette entries before interpolating. A 0/4 boundary never paints 1,2,3.
uniform sampler2DArray fieldTiles, fieldDetail, fieldOrm;
uniform sampler2D fieldMap, fieldParams;
vec2 fieldBump, gridUV, gridDx, gridDy, viewSlope;
float meshHeight, weightSum;

void fieldLayer(int id, float weight) {
  if (weight <= 0.) return;
  vec4 setting = texelFetch(fieldParams,ivec2(0,id),0);
  vec3 props = texelFetch(fieldParams,ivec2(1,id),0).xyz;
  vec3 uv = vec3(gridUV/setting.a,id);
  vec2 dx=gridDx/setting.a, dy=gridDy/setting.a;
  vec4 tile=textureGrad(fieldTiles,uv,dx,dy);
  if (setting.y > 0.) {
    // Soft height competition. Multiplying by coverage keeps unpainted layers absent.
    weight *= exp2(10.*(tile.a-.5));
    // Only residual microrelief belongs in the UVs. Bound the entire
    // excursion in texels, even for very large displacements and grazing rays.
    float texels=float(textureSize(fieldTiles,0).x);
    float fade=1.-smoothstep(1.,4.,max(length(dx),length(dy))*texels);
    if (props.y>0. && fade>0.) {
      vec2 offset=viewSlope*((tile.a-.5)*props.y-meshHeight)/setting.a;
      uv.xy += fade*offset/(1.+length(offset)*texels);
      tile=textureGrad(fieldTiles,uv,dx,dy);
    }
  }
  weightSum+=weight;
  base+=weight*tile.rgb;
  int flags=int(props.z);
  if ((flags&1)!=0) fieldBump+=weight*(textureGrad(fieldDetail,uv,dx,dy).rg*2.-1.);
  vec3 orm=vec3(1.,1.,0.);
  if ((flags&2)!=0) {
    orm=textureGrad(fieldOrm,uv,dx,dy).rgb;
    if (setting.x>0.) {
      float level=orm.r*255.;
      orm.r=min(level/128.,1.);
      fieldEmission+=weight*tile.rgb*max((level-128.)/127.,0.);
    }
  }
  surfaceAO+=weight*orm.r;
  rough+=weight*orm.g;
  metal+=weight*orm.b;
}
void fieldMix(float id,float w) {
  fieldLayer(int(id),w*(1.-fract(id)));
  if (fract(id)>0.) fieldLayer(int(id)+1,w*fract(id));
}
void fieldMaterial() {
  // Swatch coordinates are already in metres. Terrain uses the rest grid.
  gridUV=Q.xy*(abs(M.x+.29)<.001 ? 1. : texelFetch(fieldParams,ivec2(1,0),0).w);
  gridDx=dFdx(gridUV);
  gridDy=dFdy(gridUV);
  vec3 fieldDx=dFdx(C), fieldDy=dFdy(C);
  vec3 a=cross(fieldDy,n), b=cross(n,fieldDx);
  float det=dot(fieldDx,a);
  float inv=sign(det)/max(abs(det),1e-10);
  vec3 gradU=(gridDx.x*a+gridDy.x*b)*inv;
  vec3 gradV=(gridDx.y*a+gridDy.y*b)*inv;
  viewSlope=vec2(dot(gradU,v),dot(gradV,v))/max(dot(n,v),.25);
  meshHeight=dot(P-C,n);
  vec2 coord=clamp(Q.xy,vec2(0.),vec2(textureSize(fieldMap,0)-1));
  ivec2 lo=ivec2(coord), hi=min(lo+1,textureSize(fieldMap,0)-1);
  vec4 ids=vec4(texelFetch(fieldMap,lo,0).a,texelFetch(fieldMap,ivec2(hi.x,lo.y),0).a,
                texelFetch(fieldMap,ivec2(lo.x,hi.y),0).a,texelFetch(fieldMap,hi,0).a);
  base=fieldEmission=vec3(0.);
  surfaceAO=rough=metal=weightSum=0.;
  fieldBump=vec2(0.);
  if(abs(M.x+.29)<.001) fieldLayer(int(Q.z+.5),1.);
  else {
    vec2 f=fract(coord);
    float loID=floor(min(min(ids.x,ids.y),min(ids.z,ids.w)));
    if(all(lessThanEqual(ids,vec4(loID+1.)))) {
      // Same pair across this cell. Combine coverage before sampling either texture.
      fieldMix(mix(mix(ids.x,ids.y,f.x),mix(ids.z,ids.w,f.x),f.y),1.);
    } else {
      fieldMix(ids.x,(1.-f.x)*(1.-f.y));
      fieldMix(ids.y,f.x*(1.-f.y));
      fieldMix(ids.z,(1.-f.x)*f.y);
      fieldMix(ids.w,f.x*f.y);
    }
  }
  float norm=1./max(weightSum,1e-7);
  base*=norm; surfaceAO*=norm; rough*=norm; metal*=norm;
  fieldBump*=norm; fieldEmission*=norm;
  if(dot(fieldBump,fieldBump)>0.) {
    vec3 t=cross(gradV,n)*sign(dot(cross(gradU,gradV),n));
    t/=max(length(t),1e-8);
    vec3 bitangent=cross(n,t)*sign(dot(cross(n,t),gradV));
    float z=sqrt(max(.0001,1.-dot(fieldBump,fieldBump)));
    n=normalize(n*z+t*fieldBump.x+bitangent*fieldBump.y);
  }
}
