Shader "Hidden/Seric/PartPreview"
{
    Properties { _MainTex ("图集", 2D) = "white" {} }
    SubShader
    {
        Pass
        {
            Cull Off ZWrite Off ZTest Always
            Blend SrcAlpha OneMinusSrcAlpha, One OneMinusSrcAlpha
            CGPROGRAM
            #pragma vertex vert
            #pragma fragment frag
            #include "UnityCG.cginc"
            sampler2D _MainTex;
            float _Highlight;
            struct Input { float4 vertex : POSITION; float2 uv : TEXCOORD0; fixed4 color : COLOR; };
            struct Output { float4 pos : SV_POSITION; float2 uv : TEXCOORD0; fixed4 color : COLOR; };
            //保持合批网格的原始图集坐标与顶点颜色。
            Output vert(Input v) { Output o; o.pos = UnityObjectToClipPos(v.vertex); o.uv = v.uv; o.color = v.color; return o; }
            //场景遮罩保持纹理透明轮廓，预览显示原始图像。
            fixed4 frag(Output i) : SV_Target {
                fixed4 c = tex2D(_MainTex, i.uv) * i.color;
                clip(c.a - 0.015);
                return fixed4(lerp(c.rgb, fixed3(1, 0.62, 0.06), _Highlight), c.a * lerp(1, 0.48, _Highlight));
            }
            ENDCG
        }
    }
}
