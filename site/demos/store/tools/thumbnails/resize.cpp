// Makes the products' thumbnails.
#include <algorithm>
#include <cstdint>
#include <span>
#include <vector>

namespace thumbnails {

struct Size {
    int width;
    int height;
};

/// The largest size with the same proportions that fits in `box`.
constexpr Size fit(Size image, Size box) {
    const double scale = std::min(static_cast<double>(box.width) / image.width,
                                  static_cast<double>(box.height) / image.height);
    return {static_cast<int>(image.width * scale), static_cast<int>(image.height * scale)};
}

template <typename Pixel>
std::vector<Pixel> resize(std::span<const Pixel> source, Size from, Size to) {
    std::vector<Pixel> out;
    out.reserve(static_cast<std::size_t>(to.width) * to.height);
    for (int y = 0; y < to.height; ++y) {
        for (int x = 0; x < to.width; ++x) {
            const int sx = x * from.width / to.width;
            const int sy = y * from.height / to.height;
            out.push_back(source[static_cast<std::size_t>(sy) * from.width + sx]);
        }
    }
    return out;
}

}  // namespace thumbnails

int main() {
    const thumbnails::Size size = thumbnails::fit({3200, 2000}, {320, 320});
    return size.width == 320 ? 0 : 1;
}
