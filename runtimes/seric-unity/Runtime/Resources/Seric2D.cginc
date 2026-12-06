#ifndef SERIC_SKELETON_2D_INCLUDED
#define SERIC_SKELETON_2D_INCLUDED
#include "UnityCG.cginc"

sampler2D _MainTex;
fixed4 _DarkColor;
struct SericVertex { float4 vertex : POSITION; float2 uv : TEXCOORD0; fixed4 color : COLOR; };
struct SericVaryings { float4 pos : SV_POSITION; float2 uv : TEXCOORD0; fixed4 color : COLOR; half3 light : TEXCOORD1; };

//传递原生网格的顶点颜色和图集坐标。
SericVaryings SericVert(SericVertex v)
{
    SericVaryings o;
    o.pos = UnityObjectToClipPos(v.vertex);
    o.uv = v.uv;
    o.color = v.color;
    o.light = 1;
    return o;
}

//按直通透明度贴图进行双色染色，输出预乘颜色供四种混合模式使用。
fixed4 SericColor(SericVaryings i)
{
    fixed4 tex = tex2D(_MainTex, i.uv);
    fixed alpha = tex.a * i.color.a;
    return fixed4((tex.rgb * i.color.rgb + (1 - tex.rgb) * _DarkColor.rgb) * alpha, alpha);
}
#endif
