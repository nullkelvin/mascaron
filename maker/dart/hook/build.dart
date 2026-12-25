import 'package:code_assets/code_assets.dart';
import 'package:hooks/hooks.dart';
import 'package:native_toolchain_c/native_toolchain_c.dart';

/// Builds the maker's C code for the device. Dart and Flutter run this by themselves.
void main(List<String> args) => build(args, (input, output) async {
  if (!input.config.buildCodeAssets) return; // the web has no use for it
  final windows = input.config.code.targetOS == OS.windows;
  await CBuilder.library(
    name: 'mascaron_maker',
    assetName: 'src/native.dart',
    sources: ['src/mascaron_maker.c'],
    includes: ['src/include'],
    // Always for speed, also in a debug build. And no shortcuts in arithmetic: the faces are the same everywhere
    optimizationLevel: OptimizationLevel.o2,
    flags: windows ? ['/w'] : ['-g0', '-ffp-contract=off', '-w'],
    defines: windows ? {'MASCARON_MAKER_EXPORT': '__declspec(dllexport)'} : {},
    libraries: windows || input.config.code.targetOS == OS.macOS || input.config.code.targetOS == OS.iOS ? [] : ['m'],
  ).run(input: input, output: output);
});
