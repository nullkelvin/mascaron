// Compares this player with the shared reference in spec/tests.
//   g++ -std=c++17 -O2 check.cpp -o check && ./check <mascaron folder> [picture.ppm]
#include <chrono>
#include <cstdio>
#include "mascaron.hpp"
using namespace mascaron;

int main(int, char** args) {
    const std::string root = args[1];
    auto json = [&](const char* name) { std::ifstream f(root + "/spec/tests/" + name + ".json", std::ios::binary); return Json::parse(std::string(std::istreambuf_iterator<char>(f), {})); };
    double worst = 0;
    auto near = [&](double a, double b) { const double d = std::abs(a - b); if (!(d <= worst)) worst = d; };
    const auto face = Face::load(root + "/faces/windswept.masc");
    const Json want = json("moments"), &script = want["script"];
    Player p(face, script["seed"].whole());
    auto tell = [&](const Json& a) {
        const std::string what = a[1].text;
        const bool none = a.list.size() > 2 && a[2].kind == Json::None;
        if (what == "express") p.express(a[2].text); else if (what == "demo") p.demo(a[2].text); else if (what == "stop") p.stop(); else if (what == "blink") p.blink(); else if (what == "wink") p.wink(a[2].text == "left" ? Side::left : Side::right); else if (what == "mime") p.mime(a[2].text, a[3].text); else if (what == "turn") p.turn(a[2].number, a[3].number);
        else if (what == "look") { if (none) p.lookAround(); else p.look(a[2].number, a[3].number); } else if (what == "follow") { if (none) p.lookAround(); else p.follow(a[2].number, a[3].number); } else if (what == "viseme") { if (none) p.releaseMouth(); else p.viseme(a[2].whole(), a[3].number); }
        else if (what == "sounds" || what == "mimeTo") {
            std::function<double()> clock;
            if (a.list.back().kind != Json::None) { Nums at; for (auto& x : a.list.back().list) at.push_back(x.number); clock = [at, i = size_t(0)]() mutable { return at[std::min(i++, at.size() - 1)]; }; }
            const double length = a[a.list.size() - 2].number;
            if (what == "mimeTo") p.mime(a[2].text, a[3].text, 1, length, clock);
            else { std::vector<std::pair<std::string, double>> t; for (auto& x : a[2].list) t.emplace_back(x[0].text, x[1].number); p.speak(t, length, clock); }
        } else if (what == "speak" || what == "voice") { std::vector<std::pair<int, double>> t; for (auto& x : a[2].list) t.emplace_back(x[0].whole(), x[1].number); std::function<double()> clock; if (a.list.size() > 4) { Nums at; for (auto& x : a[4].list) at.push_back(x.number); clock = [at, i = size_t(0)]() mutable { return at[std::min(i++, at.size() - 1)]; }; } p.speak(t, a[3].number, clock); }
        else if (what == "shape") { std::map<std::string, double> m; for (auto& e : a[2].map) m[e.first] = e.second.number; p.shape(m); }
    };
    for (auto& l : want["learn"].list) p.learn(root + "/languages/" + l.text + ".lang");
    size_t k = 0;
    const Ints which = script["dots"].ints();
    for (int n = 0; n < script["frames"].whole(); n++) {
        for (auto& a : script["do"].list) if (a[0].whole() == n) tell(a);
        p.step(script["step"].number);
        if (k == want["moments"].list.size() || want["moments"][k]["frame"].whole() != n) continue;
        const Json& m = want["moments"][k++];
        if (m["speaking"].yes() != p.speaking()) worst = 1;
        near(p.mouthOpen(), m["mouth"][0].number); near(p.weight("smile"), m["mouth"][1].number); near(p.weight("lipsShut"), m["mouth"][2].number);
        for (int i = 0; i < 9; i++) near(p.turnedBy[i], m["turn"][i].number);
        for (size_t i = 0; i < which.size(); i++) { const int d = which[i]; const Json& w = m["dots"][i]; for (int j = 0; j < 3; j++) near(p.pos[d * 3 + j], w[j].number); near(p.visible[d], w[3].number); near(p.light[d], w[4].number); }
    }
    const double moved = worst;
    worst = 0;
    int wrong = 0;
    for (auto& r : want["read"].list) { const std::string got = p.reader.ipa(r[1].text, r[0].text); if (got != r[2].text) { wrong++; std::printf("%s\n %s\n %s\n", r[1].text.c_str(), got.c_str(), r[2].text.c_str()); } }
    const Json pictures = json("pictures");
    std::vector<uint8_t> px(240 * 200 * 4), big(800 * 800 * 4);
    for (auto& c : pictures["cases"].list) {
        Player q(face, pictures["seed"].whole());
        const std::string mode = c["mode"].text, move = c["move"].text, way = move.empty() ? "" : face->moves.at(move).group;
        q.mode = mode == "photo" ? Mode::photo : mode == "depth" ? Mode::depth : Mode::mono; q.background = Player::Color{0.2, 0.4, 0.6}; if (c["mid"].kind != Json::None) q.mid = Player::Color{c["mid"][0].number, c["mid"][1].number, c["mid"][2].number};
        q.express("smile");
        for (int i = 0; i < 30; i++) q.step(1 / 60.0);
        if (way == "enter") q.enter(move); else if (way == "exit") q.exit(move); else if (way == "fun") q.animate(move);
        for (int i = 0; i < c["frames"].whole(); i++) q.step(1 / 60.0);
        double mean[7] = {}, light[3] = {};
        const auto& d = q.dots(240, 200);
        const double n = std::max<size_t>(1, d.size());
        near(double(d.size()), c["count"].number);
        for (auto& x : d) { const double v[7] = {x.x, x.y, x.size, x.red, x.green, x.blue, x.opacity}; for (int j = 0; j < 7; j++) mean[j] += v[j] / n; }
        for (int j = 0; j < 7; j++) near(mean[j], c["mean"][j].number);
        q.paint(240, 200, px.data());
        for (size_t i = 0; i < px.size(); i++) if (i % 4 < 3) light[i % 4] += px[i] / 48000.0;
        for (int j = 0; j < 3; j++) near((light[j] - c["light"][j].number) / 100, 0);
    }
    const auto t = std::chrono::steady_clock::now();
    for (int i = 0; i < 60; i++) { p.step(1 / 60.0); p.paint(800, 800, big.data()); }
    std::printf("c++: moments %zu, largest difference %.1e, lines read differently %d, pictures %zu, off by %.1e, one frame at 800x800 %.1f ms\n", k, moved, wrong, pictures["cases"].list.size(), worst, std::chrono::duration<double, std::milli>(std::chrono::steady_clock::now() - t).count() / 60);
    return moved > 2e-4 || wrong || worst > 0.01;
}
