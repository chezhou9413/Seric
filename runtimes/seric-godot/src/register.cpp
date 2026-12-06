//向 Godot 场景模块注册 SericNode2D。
#include "SericNode2D.h"
#include <godot_cpp/godot.hpp>

static void initialize(godot::ModuleInitializationLevel level) {
    if (level == godot::MODULE_INITIALIZATION_LEVEL_SCENE) godot::ClassDB::register_class<godot::SericNode2D>();
}

static void terminate(godot::ModuleInitializationLevel) {}

extern "C" GDExtensionBool GDE_EXPORT seric_godot_init(GDExtensionInterfaceGetProcAddress api,
    GDExtensionClassLibraryPtr library, GDExtensionInitialization* init) {
    godot::GDExtensionBinding::InitObject binding(api, library, init);
    binding.register_initializer(initialize);
    binding.register_terminator(terminate);
    binding.set_minimum_library_initialization_level(godot::MODULE_INITIALIZATION_LEVEL_SCENE);
    return binding.init();
}
