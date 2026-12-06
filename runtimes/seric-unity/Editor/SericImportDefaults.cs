using UnityEditor;

namespace Seric.Unity.Editor
{
    //首次导入使用按需挂点，既有角色的完整层级与实例覆盖继续沿用。
    internal sealed class SericImportDefaults : AssetPostprocessor
    {
        private void OnPreprocessAsset()
        {
            if (assetImporter is SericSrbImporter importer && importer.importSettingsMissing)
                importer.compactHierarchy = true;
        }
    }
}
