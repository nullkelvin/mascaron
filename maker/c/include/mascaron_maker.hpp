// The Mascaron maker for C++17: turn a portrait photo into an animated 3D face made of dots.
//
//   mascaron::MadeFace face = mascaron::make(mascaron::photo("portrait.jpg"));
//   std::ofstream("ana.masc", std::ios::binary).write(reinterpret_cast<char *>(face.masc.data()), face.masc.size());
//
// With the player (mascaron.hpp): mascaron::Player player(mascaron::Face::read(face.masc));
#pragma once

#include "mascaron_maker.h"

#include <fstream>
#include <iterator>
#include <memory>
#include <optional>
#include <stdexcept>
#include <string>
#include <vector>

namespace mascaron {

/// What the face should be like. The defaults are right for most photos.
struct MakerOptions {
	std::string name = "face";
	int face = 1;                    ///< which face, if the photo has several; 1 is the biggest
	std::optional<std::string> eyes; ///< blue, green, brown, hazel, grey, amber, or a colour such as #3a7bd5; as in the photo if not set
	int nose = 0;                    ///< size of the nose in small steps, -6 to 6
	int dots = 14000;                ///< roughly how many visible dots, 4000 to 60000
	bool keep_hair = false;          ///< don't paint skin over hair that falls on the face
	bool keep_expression = false;    ///< keep the photo's expression as the resting face
	bool force = false;              ///< go on even if the photo doesn't look suitable
};

/// A finished face.
struct MadeFace {
	std::vector<uint8_t> masc;        ///< the bytes of a .masc file
	int dots = 0, height = 0;         ///< how many dots; height of the face in the photo, in pixels
	std::vector<std::string> changes; ///< what was done to the photo, such as "took out the smile"
	std::vector<std::string> notes;   ///< what could be better, for whoever chose the photo
};

/// Why a photo can't be turned into a face, in words for whoever chose the photo.
struct MakerError : std::runtime_error {
	bool can_force; ///< whether the option force would make a face anyway
	MakerError(const std::string &why, bool force) : std::runtime_error(why), can_force(force) {}
};

namespace detail {
inline MadeFace make(const void *data, size_t size, uint32_t width, uint32_t height, const MakerOptions &o) {
	const auto yes = [](bool b) { return b ? "1" : "0"; };
	std::string lines = "face=" + std::to_string(o.face) + "\nnose=" + std::to_string(o.nose) + "\ndots=" + std::to_string(o.dots) +
	                    "\nkeep_hair=" + yes(o.keep_hair) + "\nkeep_expression=" + yes(o.keep_expression) + "\nforce=" + yes(o.force) + "\nname=";
	for (char c : o.name) lines += c == '\n' || c == '\r' ? ' ' : c;
	if (o.eyes) lines += "\neyes=" + *o.eyes;
	const std::unique_ptr<mascaron_answer, void (*)(mascaron_answer *)> a(mascaron_make(data, size, width, height, lines.c_str()), mascaron_done);
	if (!a) throw std::bad_alloc();
	MadeFace face;
	std::string trouble;
	bool force = false;
	const std::string text = a->text;
	for (size_t at = 0, end; at < text.size(); at = end + 1) {
		end = text.find('\n', at);
		if (end == std::string::npos) end = text.size();
		const std::string line = text.substr(at, end - at), key = line.substr(0, line.find('=')), value = line.substr(key.size() + 1);
		if (key == "dots") face.dots = std::stoi(value);
		else if (key == "height") face.height = std::stoi(value);
		else if (key == "change") face.changes.push_back(value);
		else if (key == "note") face.notes.push_back(value);
		else if (key == "trouble") trouble = value;
		else if (key == "force") force = value == "1";
	}
	if (!a->ok) throw MakerError(trouble, force);
	face.masc.assign(a->masc, a->masc + a->masc_size);
	return face;
}
} // namespace detail

/// The bytes of a photo file.
inline std::vector<uint8_t> photo(const std::string &path) {
	std::ifstream f(path, std::ios::binary);
	if (!f) throw std::runtime_error("Can't open " + path);
	return {std::istreambuf_iterator<char>(f), {}};
}

/// Turn the bytes of a JPEG, PNG or WebP photo into a face. Takes a few seconds, so do it in a thread of its own.
inline MadeFace make(const std::vector<uint8_t> &photo, const MakerOptions &options = {}) { return detail::make(photo.data(), photo.size(), 0, 0, options); }

/// Turn pixels into a face: 4 bytes each (red, green, blue, alpha), row by row, upright and in sRGB.
inline MadeFace make_from_pixels(const uint8_t *rgba, uint32_t width, uint32_t height, const MakerOptions &options = {}) {
	if (!width || !height) throw MakerError("The photo is empty.", false);
	return detail::make(rgba, size_t(width) * height * 4, width, height, options);
}

} // namespace mascaron
