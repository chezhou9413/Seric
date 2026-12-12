// 丝线 Seric 美术管线库：按 formats（外部格式导入导出）、audio（波形解码）与 output（图集、光栅化、视频、HTML5）分层组织

mod assets;
mod atomic_file;
pub mod audio;
mod img_util;
pub mod lipsync;
pub use atomic_file::write_file_atomic;
pub use assets::{copy_project_assets, copy_project_textures, resolve_relative_assets};
pub use audio::{DecodedAudio, compute_waveform_peaks, decode_wav_bytes, encode_mono_wav_16bit, load_wav_audio};
pub use lipsync::{
    LipSyncAnalysis, LipSyncConfig, LipSyncFrame, LipSyncSegment, LipSyncViseme, LipSyncVisemeMode,
    analyze_audio_lipsync, auto_match_viseme_attachments, synthesize_demo_voice_wav,
};
pub mod formats;
pub mod output;
pub mod project_catalog;
pub mod project_package;
pub mod single_file;

pub use formats::dragonbones::{DragonBonesReport, import_dragonbones_to_package};
pub use formats::live2d::{Live2DImportReport, import_live2d_to_package, import_live2d_to_skeleton};
pub use formats::psd::{
    PsdImportReport, PsdMergeReport, import_psd_to_package, import_psd_to_skeleton,
    merge_psd_into_skeleton, prepare_psd_merge,
};
pub use formats::spine::{
    SpineExportOptions, SpineExportReport, SpineImportReport, encode_skeleton_to_spine_skel,
    export_skeleton_to_spine_json, export_spine_to_files, export_spine_with_options,
    import_spine_json_to_skeleton, import_spine_to_package,
};
pub use output::apng_webp::{export_animated_webp, export_apng, export_spritesheet};
pub use output::atlas_packer::{AtlasReport, pack_skeleton_atlas};
pub use output::html_export::export_interactive_html_with_options;
pub use output::rasterizer::{ExportOptions, ExportProgress, export_gif, export_png_sequence, export_single_frame};
pub use output::texture_packer::{
    PackedPageInfo, PackedRegionInfo, TexturePackReport, TexturePackSettings,
    pack_folder_to_atlas, pack_image_list_to_atlas,
};
pub use output::texture_unpacker::{
    AtlasInspectPage, AtlasInspectRegion, AtlasInspectReport, TextureUnpackReport,
    TextureUnpackSettings, inspect_spine_atlas, unpack_spine_atlas,
};
pub use output::video_export::{VideoFormat, export_video, is_ffmpeg_available};
