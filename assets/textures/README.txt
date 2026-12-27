Terrain / seven materials / 1254 x 1254 / repeat both UV axes
Numbers follow the visual pass. 7 is awaiting visual review.

Albedo    RGB sRGB. Also supplies the lava emission hue.
Height    16-bit linear grayscale. White is high.
NormalGL  Linear tangent space +Y. Invert green for DirectX.
ORM       Linear RGB8. Custom red channel requires decoding.

GLSL with normalized texture samples, neutral stored at byte 128

vec3 packedMap = texture(ormMap, uv).rgb;
float level = packedMap.r * 255.0;
float ao = min(level / 128.0, 1.0);
float emission = max((level - 128.0) / 127.0, 0.0);
float roughness = packedMap.g;
float metallic = packedMap.b;
vec3 radiance = linearAlbedo * emission * emissionStrength;

Apply ao to ambient lighting. Add radiance separately. Only 4 and 5 emit.
Filtered red samples average light and occlusion together by design.
Basalt and sandstone also use AO + glow, with red capped at 128.

Suggested full black-to-white displacement as a fraction of tile width
1 Sand and sandstone  0.021
2 Broken rocks        0.069
3 Grass and moss      0.014
4 Lava                0.019
5 Cracked lava        0.038
6 Solid ice           0.005
8 Snow                0.026
Subtract a height midpoint of 0.5 for centered displacement.
The normals include the full height gradient. Avoid doubling slopes if
your renderer computes additional normals from displaced geometry.
Surface properties and depths are estimated from the approved images.
