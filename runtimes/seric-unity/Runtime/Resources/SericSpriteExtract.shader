Shader "Hidden/Seric/SpriteExtract"
{
    Properties { _MainTex ("原图", 2D) = "white" {} _AlphaTex ("透明度", 2D) = "white" {} _Split ("独立透明度", Float) = 0 }
    SubShader
    {
        Pass
        {
            Cull Off ZWrite Off ZTest Always Blend Off
            CGPROGRAM
            #pragma vertex vert_img
            #pragma fragment Extract
            #include "UnityCG.cginc"
            sampler2D _MainTex, _AlphaTex;
            half _Split;
            //独立透明度图用于移动端压缩精灵。
            half4 Extract(v2f_img i) : SV_Target
            {
                half4 colour = tex2D(_MainTex, i.uv);
                if (_Split > 0) colour.a = tex2D(_AlphaTex, i.uv).r;
                return colour;
            }
            ENDCG
        }
    }
}
