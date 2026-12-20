// Private worker for capture.observe(). No monitor capture, files or pixel output.
#define WIN32_LEAN_AND_MEAN
#define NOMINMAX
#include <windows.h>
#include <dwmapi.h>
#include <d3d11_4.h>
#include <winrt/Windows.Foundation.h>
#include <winrt/Windows.Graphics.Capture.h>
#include <winrt/Windows.Graphics.DirectX.Direct3D11.h>
#include <windows.graphics.capture.interop.h>
#include <windows.graphics.directx.direct3d11.interop.h>
#include <algorithm>
#include <cstdint>
#include <cstdio>
#include <cstdlib>
#include <cwchar>
#include <memory>
#include <stdexcept>
#include <vector>

namespace capture = winrt::Windows::Graphics::Capture;
namespace dx = winrt::Windows::Graphics::DirectX;
using ::Windows::Graphics::DirectX::Direct3D11::IDirect3DDxgiInterfaceAccess;
using winrt::check_hresult;
using winrt::com_ptr;

struct Frame {
    int64_t frame_ns, observed_ns;
    unsigned changed, bright, samples;
};

int64_t qpc_ns() {
    static const auto hz = [] {
        LARGE_INTEGER frequency;
        winrt::check_bool(QueryPerformanceFrequency(&frequency));
        return frequency.QuadPart;
    }();
    LARGE_INTEGER ticks;
    winrt::check_bool(QueryPerformanceCounter(&ticks));
    return ticks.QuadPart / hz * 1'000'000'000 + ticks.QuadPart % hz * 1'000'000'000 / hz;
}

void check_window(HANDLE process, DWORD pid, HWND window) {
    DWORD owner = 0;
    if (!pid || GetProcessId(process) != pid || WaitForSingleObject(process, 0) != WAIT_TIMEOUT ||
        !GetWindowThreadProcessId(window, &owner) || owner != pid ||
        GetAncestor(window, GA_ROOT) != window || !IsWindowVisible(window) || IsIconic(window)) {
        throw std::runtime_error("Expected a visible top-level window of the verified test process");
    }
}

// WGC normally uses the DWM bounds, excluding invisible resize borders.
POINT client_origin(HWND window, winrt::Windows::Graphics::SizeInt32 size) {
    RECT bounds;
    check_hresult(DwmGetWindowAttribute(window, DWMWA_EXTENDED_FRAME_BOUNDS, &bounds, sizeof bounds));
    auto matches = [&] {
        return bounds.right - bounds.left == size.Width && bounds.bottom - bounds.top == size.Height;
    };
    if (!matches()) {
        winrt::check_bool(GetWindowRect(window, &bounds));
        if (!matches()) throw std::runtime_error("Window and capture bounds disagree");
    }
    POINT origin{};
    winrt::check_bool(ClientToScreen(window, &origin));
    return {origin.x - bounds.left, origin.y - bounds.top};
}

struct Sampler {
    com_ptr<ID3D11Device> device;
    com_ptr<ID3D11DeviceContext> context;
    com_ptr<ID3D11Texture2D> staging;
    unsigned x, y, width, height, rows;
    std::vector<uint8_t> previous;

    Sampler(unsigned left, unsigned top, unsigned w, unsigned h)
        : x(left), y(top), width(w), height(h), rows(std::min(h, 16u)), previous(w * rows * 4) {
        check_hresult(D3D11CreateDevice(nullptr, D3D_DRIVER_TYPE_HARDWARE, nullptr,
            D3D11_CREATE_DEVICE_BGRA_SUPPORT, nullptr, 0, D3D11_SDK_VERSION,
            device.put(), nullptr, context.put()));
        context.as<ID3D11Multithread>()->SetMultithreadProtected(TRUE);
        D3D11_TEXTURE2D_DESC desc{};
        desc.Width = width;
        desc.Height = rows;
        desc.MipLevels = desc.ArraySize = desc.SampleDesc.Count = 1;
        desc.Format = DXGI_FORMAT_B8G8R8A8_UNORM;
        desc.Usage = D3D11_USAGE_STAGING;
        desc.CPUAccessFlags = D3D11_CPU_ACCESS_READ;
        check_hresult(device->CreateTexture2D(&desc, nullptr, staging.put()));
    }

    dx::Direct3D11::IDirect3DDevice projected_device() const {
        com_ptr<IInspectable> projected;
        check_hresult(CreateDirect3D11DeviceFromDXGIDevice(device.as<IDXGIDevice>().get(), projected.put()));
        return projected.as<dx::Direct3D11::IDirect3DDevice>();
    }

    Frame sample(capture::Direct3D11CaptureFrame const& frame, bool baseline) {
        Frame result{frame.SystemRelativeTime().count() * 100, 0, 0, 0, rows * width};
        com_ptr<ID3D11Texture2D> source;
        check_hresult(frame.Surface().as<IDirect3DDxgiInterfaceAccess>()->GetInterface(
            __uuidof(ID3D11Texture2D), source.put_void()));
        for (unsigned r = 0; r < rows; ++r) {
            unsigned line = y + r * height / rows;
            D3D11_BOX box{x, line, 0, x + width, line + 1, 1};
            context->CopySubresourceRegion(staging.get(), 0, 0, r, 0, source.get(), 0, &box);
        }
        // A single, bounded readback per frame. Never map the whole window.
        D3D11_MAPPED_SUBRESOURCE mapped;
        check_hresult(context->Map(staging.get(), 0, D3D11_MAP_READ, 0, &mapped));
        for (unsigned r = 0; r < rows; ++r) {
            auto pixel = static_cast<uint8_t const*>(mapped.pData) + r * mapped.RowPitch;
            auto prev = previous.data() + r * width * 4;
            for (unsigned column = 0; column < width; ++column, pixel += 4, prev += 4) {
                if (!baseline && (std::abs(pixel[0] - prev[0]) >= 4 ||
                                  std::abs(pixel[1] - prev[1]) >= 4 ||
                                  std::abs(pixel[2] - prev[2]) >= 4)) ++result.changed;
                if (pixel[0] + pixel[1] + pixel[2] >= 3 * 128) ++result.bright;
                std::copy_n(pixel, 3, prev);
            }
        }
        context->Unmap(staging.get(), 0);
        result.observed_ns = qpc_ns();
        return result;
    }
};

void observe(DWORD pid, HWND window, int x, int y, int width, int height, DWORD max_ms,
             HANDLE process, HANDLE ready, HANDLE stop) {
    check_window(process, pid, window);
    RECT area;
    winrt::check_bool(GetClientRect(window, &area));
    if (!max_ms || max_ms > 120000 || width < 1 || height < 1 || width > 1024 || height > 1024 ||
        x < 0 || y < 0 || x > area.right - width || y > area.bottom - height)
        throw std::runtime_error("Capture duration or client area outside limits");

    if (!capture::GraphicsCaptureSession::IsSupported())
        throw std::runtime_error("Windows Graphics Capture unavailable");
    auto factory = winrt::get_activation_factory<capture::GraphicsCaptureItem, IGraphicsCaptureItemInterop>();
    capture::GraphicsCaptureItem item{nullptr};
    check_hresult(factory->CreateForWindow(window, winrt::guid_of<capture::IGraphicsCaptureItem>(),
                                          winrt::put_abi(item)));
    check_window(process, pid, window);
    auto size = item.Size();
    auto offset = client_origin(window, size);
    x += offset.x;
    y += offset.y;
    if (x < 0 || y < 0 || x > size.Width - width || y > size.Height - height)
        throw std::runtime_error("Region outside captured surface");

    Sampler sampler(x, y, width, height);
    auto pool = capture::Direct3D11CaptureFramePool::CreateFreeThreaded(
        sampler.projected_device(), dx::DirectXPixelFormat::B8G8R8A8UIntNormalized, 3, size);
    auto session = pool.CreateCaptureSession(item);
    session.IsCursorCaptureEnabled(false);
    auto arrived = std::make_shared<winrt::handle>(CreateEventW(nullptr, FALSE, FALSE, nullptr));
    winrt::check_bool(arrived->get());
    auto token = pool.FrameArrived([arrived](auto const&, auto const&) { SetEvent(arrived->get()); });
    HANDLE signals[]{stop, process, arrived->get()};
    std::vector<Frame> frames;
    frames.reserve(256 + max_ms / 4);
    session.StartCapture();
    auto deadline = GetTickCount64() + max_ms;
    for (;;) {
        auto now = GetTickCount64();
        if (now >= deadline) throw std::runtime_error("Capture exceeded max_ms");
        auto state = WaitForMultipleObjects(3, signals, FALSE, static_cast<DWORD>(deadline - now));
        if (state == WAIT_OBJECT_0) break;
        if (state == WAIT_TIMEOUT) throw std::runtime_error("Capture exceeded max_ms");
        if (state != WAIT_OBJECT_0 + 2) throw std::runtime_error("Test process exited or wait failed");
        // An event can represent several queued frames.
        while (auto frame = pool.TryGetNextFrame()) {
            check_window(process, pid, window);
            auto content = frame.ContentSize();
            if (content.Width != size.Width || content.Height != size.Height)
                throw std::runtime_error("Capture target resized during observation");
            auto row = sampler.sample(frame, frames.empty());
            frame.Close();
            if (!frames.empty() && row.frame_ns < frames.back().frame_ns)
                throw std::runtime_error("Capture clock moved backwards");
            frames.push_back(row);
            if (frames.size() == 1) winrt::check_bool(SetEvent(ready));
            if (GetTickCount64() >= deadline || WaitForSingleObject(stop, 0) == WAIT_OBJECT_0) break;
        }
    }
    pool.FrameArrived(token);
    session.Close();
    pool.Close();
    check_window(process, pid, window);
    // Keep console I/O out of the measured interval.
    for (auto const& row : frames)
        std::printf("%lld %lld %u %u %u\n", row.frame_ns, row.observed_ns,
                    row.changed, row.bright, row.samples);
}

int wmain(int argc, wchar_t** argv) try {
    if (argc == 2 && std::wcscmp(argv[1], L"--adapters") == 0) {
        com_ptr<IDXGIFactory1> factory;
        check_hresult(CreateDXGIFactory1(__uuidof(IDXGIFactory1), factory.put_void()));
        for (UINT n = 0;; ++n) {
            com_ptr<IDXGIAdapter1> adapter;
            auto hr = factory->EnumAdapters1(n, adapter.put());
            if (hr == DXGI_ERROR_NOT_FOUND) return 0;
            check_hresult(hr);
            DXGI_ADAPTER_DESC1 desc{};
            check_hresult(adapter->GetDesc1(&desc));
            if (!(desc.Flags & DXGI_ADAPTER_FLAG_SOFTWARE))
                std::printf("%04x:%04x %ld,%lu\n", desc.VendorId, desc.DeviceId,
                            desc.AdapterLuid.HighPart, desc.AdapterLuid.LowPart);
        }
    }
    if (argc != 11) throw std::runtime_error("Use the Python capture.observe driver");
    winrt::check_bool(SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2));
    winrt::init_apartment();
    auto number = [&](int i) { return std::wcstoull(argv[i], nullptr, 10); };
    observe(static_cast<DWORD>(number(1)), reinterpret_cast<HWND>(number(2)),
            _wtoi(argv[3]), _wtoi(argv[4]), _wtoi(argv[5]), _wtoi(argv[6]),
            static_cast<DWORD>(number(7)), reinterpret_cast<HANDLE>(number(8)),
            reinterpret_cast<HANDLE>(number(9)), reinterpret_cast<HANDLE>(number(10)));
    return 0;
} catch (winrt::hresult_error const& error) {
    std::fprintf(stderr, "WGC error 0x%08x\n", static_cast<unsigned>(error.code()));
    return 1;
} catch (std::exception const& error) {
    std::fprintf(stderr, "%s\n", error.what());
    return 1;
}
