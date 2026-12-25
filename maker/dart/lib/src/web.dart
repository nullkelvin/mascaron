import 'dart:js_interop';
import 'dart:js_interop_unsafe';
import 'dart:typed_data';

import 'web_maker.dart' deferred as web;

/// The JavaScript maker, which runs in a worker. It is loaded only when the first face is made.
final Future<JSObject> _maker = () async {
  await web.loadLibrary();
  JSObject blob(JSAny part, String type) => globalContext.getProperty<JSFunction>('Blob'.toJS).callAsConstructor([part].toJS, {'type': type}.jsify());
  final url = globalContext.getProperty<JSObject>('URL'.toJS), address = url.callMethod<JSString>('createObjectURL'.toJS, blob(web.code.toJS, 'text/javascript'));
  final module = await importModule(address).toDart;
  url.callMethod<JSAny?>('revokeObjectURL'.toJS, address);
  final packed = Uint8List(web.size);
  // five letters for four bytes, see maker/tools/translate.py
  int at = 0;
  int letter(int c) => c - 35 - (c > 63 ? 1 : 0) - (c > 92 ? 1 : 0);
  for (final part in web.parts) {
    for (var i = 0; i < part.length; i += 5) {
      var v = 0;
      for (var k = 4; k >= 0; k--) {
        v = v * 85 + letter(part.codeUnitAt(i + k));
      }
      for (var k = 0; k < 4 && at < packed.length; k++, v = v ~/ 256) {
        packed[at++] = v % 256;
      }
    }
  }
  final stream = blob(
    packed.toJS,
    '',
  ).callMethod<JSObject>('stream'.toJS).callMethod<JSObject>('pipeThrough'.toJS, globalContext.getProperty<JSFunction>('DecompressionStream'.toJS).callAsConstructor('deflate-raw'.toJS));
  final wasm = globalContext.getProperty<JSFunction>('Response'.toJS).callAsConstructor<JSObject>(stream);
  await module.callMethod<JSPromise>('use'.toJS, wasm).toDart;
  return module;
}();

/// The .masc file, or null if there is none, and lines of name=value.
Future<(Uint8List?, String)> make(Uint8List photo, int width, int height, String options) async {
  final module = await _maker;
  final answer = await module.callMethod<JSPromise<JSObject>>('run'.toJS, photo.toJS, width.toJS, height.toJS, options.toJS).toDart;
  final masc = answer.getProperty<JSUint8Array>('masc'.toJS).toDart;
  return (masc.isEmpty ? null : masc, answer.getProperty<JSString>('text'.toJS).toDart);
}
