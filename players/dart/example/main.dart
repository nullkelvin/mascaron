import 'package:flutter/material.dart';
import 'package:mascaron/mascaron.dart';

/// Needs `assets/ana.masc` in your pubspec.yaml: any face that you made, or windswept.masc from the project.
Future<void> main() async {
  WidgetsFlutterBinding.ensureInitialized();
  final player = Player(await loadFace('assets/ana.masc'), mode: DotMode.photo);
  player.express('smile');

  runApp(
    MaterialApp(
      home: Scaffold(
        backgroundColor: const Color(0xff0f2224),
        body: Center(
          child: GestureDetector(
            onTap: () => player.mime('Hello! Nice to meet you.', 'en'),
            child: SizedBox.square(dimension: 320, child: MascaronFace(player)),
          ),
        ),
      ),
    ),
  );
}
