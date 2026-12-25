// The shared check, see maker/test/expected.txt:   maker/check.sh cpp
// Usage: test <folder of the project> <folder for the faces>
#include "mascaron_maker.hpp"

#include <cassert>
#include <iostream>
#undef assert
#define assert(x) if (!(x)) { std::cerr << "Wrong: " #x "\n"; return 1; }

int main(int, char **argv) {
	const std::string home = argv[1], out = argv[2];
	const auto save = [&](const char *name, const mascaron::MadeFace &f) { std::ofstream(out + "/" + name + ".masc", std::ios::binary).write(reinterpret_cast<const char *>(f.masc.data()), std::streamsize(f.masc.size())); };
	const auto photo = mascaron::photo(home + "/tests/head.jpg");
	const auto plain = mascaron::make(photo);
	assert(plain.dots > 14000 && plain.height > 400);
	save("plain", plain);

	mascaron::MakerOptions o;
	o.name = "Ana", o.eyes = "green", o.nose = -3, o.dots = 8000, o.keep_hair = o.keep_expression = true;
	save("options", mascaron::make(photo, o));

	const auto pixels = mascaron::photo(home + "/maker/test/head.rgba");
	bool small = false;
	try { mascaron::make_from_pixels(pixels.data(), 100, 100); } catch (const mascaron::MakerError &e) { small = e.can_force && std::string(e.what()).find("pixels tall") != std::string::npos; }
	assert(small);
	o = {};
	o.force = true;
	const auto forced = mascaron::make_from_pixels(pixels.data(), 100, 100, o);
	assert(forced.notes.size() == 1);
	save("pixels", forced);

	bool wrong = false;
	try { mascaron::make({1, 2, 3}); } catch (const mascaron::MakerError &e) { wrong = !e.can_force; std::cout << e.what() << "\n"; }
	assert(wrong);
}
