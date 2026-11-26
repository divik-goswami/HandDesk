# HandDesk — Full Implementation Plan & Technical Roadmap

HandDesk is a standalone, high-performance native Windows desktop application written in Rust for real-time webcam hand tracking and gesture-based desktop control.

---

## 1. System Architecture & Pipeline

The system is architected as an asynchronous, non-blocking pipeline spanning three dedicated OS threads with bounded lock-free message channels to ensure zero latency buildup.

```mermaid
flowchart LR
    subgraph CameraThread["Camera Thread (Media Foundation)"]
        Cam[Hardware Webcam] -->|YUYV / NV12 / MJPEG| Poll[Poll Frame]
        Poll -->|RGB24 Frame| DropCam{Bounded(1) Full?}
        DropCam -->|Drop Stale| Chan1[raw_frame_tx]
        DropCam -->|Push Fresh| Chan1
    end

    subgraph InferenceThread["Inference Thread (DirectML / CPU)"]
        Chan1 -->|raw_frame_rx| Track[HandTracker Engine]
        Track --> ROI{Active Hand ROI?}
        ROI -->|Yes: Fast Path| Crop[224x224 Oriented Crop]
        ROI -->|No: Slow Path| Palm[192x192 Palm SSD Detector]
        Palm --> Crop
        Crop --> LmModel[21-Point Hand Landmark Regressor]
        LmModel --> Predict[Predictive Lead & Enlarge]
        Predict --> Filter[One Euro Filter Smoothing]
        Filter --> Chan2[payload_tx]
    end

    subgraph UIThread["UI Thread (eframe / egui)"]
        Chan2 -->|payload_rx| Canvas[Canvas Renderer]
        Canvas --> Tex[Upload GPU Texture]
        Canvas --> Paint[Draw 21 Joints & Bones]
        Canvas --> HUD[Render Latency HUD]
        Canvas --> Settings[Settings Side Panel]
    end

    subgraph FuturePhases["Phase 2-4 Extension Points"]
        Filter -.-> Gestures[Gesture Engine (Phase 2 & 5)]
        Gestures -.-> Actions[Action Executor (Phase 3 & 4)]
        Actions -.-> WinAPI[Windows SendInput / ShellExecute]
    end
```

### Workspace Crate Structure
```
Stratum/
├── apps/
│   └── handdesk/            # Application binary: egui UI, pipeline wiring, HUD, config
├── crates/
│   ├── camera/              # CameraBackend trait & Media Foundation driver (nokhwa)
│   ├── tracker/             # Palm detection, landmark regression, crop math, re-tracking
│   ├── filter/              # One Euro Filter (1D, 3D, and 21-point hand smoother)
│   ├── gestures/            # [Stub -> Phase 2] Static & dynamic gesture classification
│   └── actions/             # [Stub -> Phase 4] OS action dispatch (mouse, keyboard, volume)
├── models/
│   ├── palm_detection.onnx  # MediaPipe SSD palm detector (192x192)
│   └── hand_landmark.onnx   # MediaPipe 21-point 3D landmark regressor (224x224)
├── DirectML.dll             # Microsoft DirectML runtime for GPU acceleration
└── HandDesk.exe             # Native standalone executable
```

---

## 2. Phase-by-Phase Roadmap

```mermaid
flowchart TD
    P1["Phase 1: Live Hand Tracking Visualizer (COMPLETED)"]
    P2["Phase 2: Static Gestures & Custom Gesture Recording Studio"]
    P3["Phase 3: Cursor Control & Mouse Emulation"]
    P4["Phase 4: Gesture-to-Action Binding System"]
    P5["Phase 5: Dynamic Trajectory & Motion Gestures"]
    P6["Phase 6: Production Polish & Installer"]

    P1 --> P2
    P2 --> P3
    P3 --> P4
    P4 --> P5
    P5 --> P6
```

---

### Phase 1: Live Hand Tracking Visualizer `[COMPLETED]`

- [x] **Webcam Ingestion**: Windows Media Foundation backend (`nokhwa`) with format negotiation (YUYV, NV12, MJPEG) behind `CameraBackend` trait.
- [x] **ONNX Model Pipeline**: MediaPipe Palm SSD (192×192) and 21-point 3D Landmark Model (224×224) running via `ort` 2.x with DirectML hardware acceleration.
- [x] **Shared Environment**: Process-wide singleton `OnceLock<Arc<ort::Environment>>` preventing multi-session initialization failures.
- [x] **Skeleton Overlay**: 21 joint dots, connecting bone lines, enlarged fingertips, mirrored video alignment, distinct hand colors (Cyan left, Orange right).
- [x] **Milestone 3 Re-Tracking Optimization**: Predictive velocity ROI extraction bypassing palm detection during continuous tracking.
- [x] **Zero-Lag Smoothing**: One Euro Filter with normalized coordinate scaling ($\beta = 15.0$) eliminating trailing latency during fast hand sweeps.
- [x] **HUD & Settings Panel**: Real-time FPS, per-stage latency breakdown (Capture / Inference / Render ms), resolution selection, smoothing sliders, dark canvas mode.
- [x] **Unit & Integration Tests**: 7 automated tests covering filter behavior, coordinate transformations, oriented cropping, and end-to-end model inference.

---

### Phase 2: Static Gesture Recognition & Custom Gesture Recording Studio `[NEXT UP]`

#### Objective
Enable both pre-defined static hand pose detection and a **built-in Gesture Recording Studio** where users can record custom hand poses, name them, and select which gesture to assign to desktop and cursor functions.

#### Technical Implementation Plan
1. **Geometric Feature Extraction (`crates/gestures/src/features.rs`)**:
   - **Hand-Centric Normalization**: Translate all 21 points so the wrist (Landmark 0) is at origin `(0, 0, 0)`.
   - **Scale Invariance**: Normalize landmark distances by the palm span (wrist to middle knuckle, Landmarks 0 $\to$ 9).
   - **Finger Curl Angles**: Compute interior joint angles for each finger chain:
     $$\cos(\theta) = \frac{\vec{u} \cdot \vec{v}}{\|\vec{u}\| \|\vec{v}\|}$$
     Classifies each finger as `Open`, `HalfCurled`, or `Curled`.
   - **Inter-Fingertip Distance Matrix**: Relative distances between thumb tip (Landmark 4) and other fingertips (Landmarks 8, 12, 16, 20).
   - **Feature Vector**: A compact 15-dimensional invariant descriptor per hand (5 curl angles, 4 fingertip distances, 6 knuckle plane normals).

2. **Built-in Core Gestures (`crates/gestures/src/classifier.rs`)**:
   - `Fist`: All 4 fingers curled tightly, thumb folded across fingers.
   - `OpenPalm`: All 5 fingers extended and spread outward.
   - `Pinch`: Distance between thumb tip and index tip $< \text{threshold}$ while other fingers are open or neutral.
   - `Point`: Index finger fully extended; middle, ring, pinky curled.
   - `Peace` (V-Sign): Index and middle fingers extended in a V-shape; ring and pinky curled.
   - `ThumbsUp`: Thumb extended upwards ($\Delta y < 0$), all 4 fingers fully curled.

3. **Interactive Gesture Recording Studio (`crates/gestures/src/recorder.rs` & `apps/handdesk/src/ui/recorder_modal.rs`)**:
   - **In-App Recording Flow**:
     - User clicks **"➕ Record New Gesture"** in the UI.
     - 3-second visual countdown with canvas indicator ("Hold your hand pose steady...").
     - Records 45 consecutive landmark frames (~1.5s) while the user holds their custom pose (e.g. *Rock On / Horns*, *OK Sign*, *Three Fingers*, *Finger Gun*, *Vulcan Salute*).
     - Computes the mean feature vector $\vec{\mu}$ and standard deviation tolerance envelope $\vec{\sigma}$.
     - Prompts user to name the custom gesture (e.g., `"RockOn"`, `"OK_Sign"`, `"FingerGun"`).
     - Persists recorded gesture templates into `%APPDATA%/HandDesk/gestures.json`.
     - Users can test, re-record, or delete custom gestures at any time.

4. **Multi-Template Matching Engine (`crates/gestures/src/matcher.rs`)**:
   - Compares the live hand's feature vector against all registered templates (both built-in and user-recorded) using weighted cosine similarity and Euclidean distance:
     $$\text{Similarity}(\vec{f}, \vec{\mu}) = \frac{\vec{f} \cdot \vec{\mu}}{\|\vec{f}\| \|\vec{\mu}\|}$$
   - Live confidence bar ($0\% - 100\%$) displayed in real time showing which gesture is active.

5. **Gesture Selection & Function Assignment Interface (`apps/handdesk/src/ui/gesture_assignment.rs`)**:
   - An intuitive management panel allowing users to choose and select which gesture drives each function:
     - **Cursor Clutch (Engage Pointer)**: Dropdown selecting from any built-in (`Point`, `OpenPalm`, etc.) or recorded gesture.
     - **Primary Click / Drag**: Dropdown selecting gesture (default: `Pinch`).
     - **Secondary (Right) Click**: Dropdown selecting gesture (default: `Thumb-Middle Pinch` or custom).
     - **Scroll Trigger**: Dropdown selecting gesture.
     - **Action Slots 1-4**: Assign any custom recorded gesture to trigger application commands.
   - **Live Recognition Feedback**: When you perform a gesture in front of the camera, the corresponding function slot illuminates with a green status badge and match percentage.

6. **Temporal Debouncing & Hysteresis (`crates/gestures/src/debouncer.rs`)**:
   - Sliding window state machine requiring $N$ consecutive positive frames (default: 3 frames / ~100ms) to trigger a gesture and $M$ negative frames (default: 2 frames / ~60ms) to release it, eliminating accidental flickering.

---

### Phase 3: Cursor Control & Mouse Emulation `[COMPLETED]`

#### Objective
Enable smooth, intuitive mouse cursor navigation and clicking using hand movements without unintended drift or fatigue.

#### Technical Implementation Plan
1. **Clutch State Machine (`crates/actions/src/cursor/clutch.rs`)**:
   - A distinct "clutch" pose (e.g. index pointing or custom gesture) activates cursor navigation mode.
   - Dual-mode support: `Hold` (active while held) and `Toggle` (latch on/off).
   - Releasing the clutch freezes the cursor cleanly to eliminate departure drift.
2. **Coordinate Mapping & Active Interaction Box (`crates/actions/src/cursor/mapping.rs`)**:
   - Maps a central configurable sub-rectangle (default: 65% FOV) of the camera frame to the full Windows desktop resolution.
   - Non-linear acceleration curve: slow movements enable 1-pixel targeting; fast movements traverse multi-monitor displays effortlessly.
   - Dual tracking anchor: Index Fingertip (Landmark 8) for high precision, or Palm Center for ultra-steady motion.
   - Dedicated cursor One Euro filter completely eliminates hand jitter.
3. **Click & Drag Mechanics (`crates/actions/src/cursor/mouse.rs`)**:
   - `Primary Click / Drag` (default: Pinch or custom gesture): Left-click down and hold for drag-and-drop; release to drop.
   - `Secondary Click` (default: Peace or custom gesture): Native Windows right-click.
4. **Windows Native Input Injection (`crates/actions/src/windows/send_input.rs`)**:
   - Thread-safe native Windows input dispatch via `SetCursorPos` and `SendInput` (`MOUSEEVENTF_LEFTDOWN`, `MOUSEEVENTF_LEFTUP`, `MOUSEEVENTF_RIGHTDOWN`, `MOUSEEVENTF_RIGHTUP`).
   - Virtual screen coordinate boundary handling for multi-monitor setups.
5. **UI & Canvas Feedback (`apps/handdesk/src/ui/canvas.rs`, `settings.rs`, `hud.rs`)**:
   - Canvas Active Interaction Box overlay with live `● CURSOR ENGAGED` indicator and targeting reticle.
   - Dedicated `🖱 Cursor` tab in settings for speed, acceleration, box scale, and clutch mode tuning.
   - Real-time HUD engagement telemetry.

---

### Phase 4: Gesture-to-Action Binding System `[COMPLETED]`

#### Objective
Allow users to bind static and dynamic gestures to desktop actions and keyboard shortcuts through a clean settings UI.

#### Technical Implementation Plan
1. **Action Dispatch Engine (`crates/actions/src/dispatcher.rs`)**:
   - Comprehensive action catalogue:
     - `Media`: Play/Pause, Next Track, Previous Track, Stop (`VK_MEDIA_PLAY_PAUSE`, etc.).
     - `Volume`: Volume Up, Volume Down, Mute (`VK_VOLUME_UP`, `VK_VOLUME_DOWN`, `VK_VOLUME_MUTE`).
     - `Window Management`: Snap Left/Right (`Win + Left/Right`), Minimize (`Win + Down`), Maximize (`Win + Up`), Task View (`Win + Tab`), Switch Window (`Alt + Tab`), Show Desktop (`Win + D`).
     - `Virtual Desktops`: Switch Left (`Ctrl + Win + Left`), Switch Right (`Ctrl + Win + Right`).
     - `Browser Navigation`: Back, Forward, Refresh (`F5`).
     - `Standard Shortcuts`: Copy (`Ctrl + C`), Paste (`Ctrl + V`), Undo (`Ctrl + Z`), Select All (`Ctrl + A`), Screenshot (`Win + Shift + S`).
     - `Custom Hotkeys & App Launch`: Arbitrary key combinations and process/URI launch (`cmd /C start`).
   - Trigger mode support:
     - `OnTrigger`: Single-shot trigger on gesture activation (re-arming requires releasing hand).
     - `RepeatWhileHeld`: Cadence repetition (e.g. 200ms) for smooth volume adjustments.
     - Hand filtering: `Any`, `Left`, `Right` specific hand assignment.
2. **Binding Configuration Schema (`apps/handdesk/src/config.rs`)**:
   - TOML serialization of user-defined `GestureActionRule` vector with automatic fallback defaults.
3. **Interactive Binding UI (`apps/handdesk/src/ui/settings.rs`)**:
   - Dedicated `⚡ Actions` settings tab to browse, toggle, create, and delete rules.
   - Dynamic pickers for gesture, hand, action, and trigger mode.
   - Real-time `● ACTIVE` badge lighting up when rule condition is met.
4. **On-Screen Toast Notifications (`apps/handdesk/src/ui/canvas.rs`)**:
   - Dynamic glowing banner appearing at top center of canvas whenever an action is triggered:
     `⚡ Triggered: Media: Play / Pause (ThumbsUp)`.

---

### Phase 5: Dynamic Trajectory & Motion Gestures

#### Objective
Recognize spatio-temporal, trajectory-based dynamic gestures (swipes, circles, air taps, waving) using motion vector analysis over a sliding frame history.

#### Technical Implementation Plan
1. **Dynamic Motion Trajectory Buffer (`crates/gestures/src/dynamic/trajectory.rs`)**:
   - Ring buffer of palm center and fingertip positions across the last 30 frames (~1.0s history).
   - Compute motion vectors, instantaneous velocity, curvature, and directionality.
2. **Heuristic Motion Detectors (`crates/gestures/src/dynamic/heuristics.rs`)**:
   - `SwipeLeft` / `SwipeRight`: Rapid horizontal hand translation with low vertical variance.
   - `SwipeUp` / `SwipeDown`: Rapid vertical hand movement.
   - `AirTap`: Quick forward motion ($+z$) followed immediately by retraction.
   - `CircleClockwise` / `CounterClockwise`: Angular accumulation $> 2\pi$ around bounding box centroid.
3. **Continuous Motion Streaming**:
   - Output continuous parameter streams (e.g. hand horizontal velocity for virtual desktop sliding or continuous volume scrubbing).

---

### Phase 6: Production Polish, Background Mode & Installer

#### Objective
Package HandDesk into a production-grade, background-running Windows desktop utility that consumes minimal system resources.

#### Technical Implementation Plan
1. **System Tray & Headless Background Mode (`apps/handdesk/src/tray.rs`)**:
   - Integration with `tray-icon` crate.
   - Minimize-to-tray on window close (`WM_CLOSE` handling).
   - Context menu: *Show Visualizer*, *Pause Tracking*, *Settings*, *Exit*.
2. **Global System Hotkey (`apps/handdesk/src/hotkey.rs`)**:
   - System-wide hotkey (e.g., `Ctrl + Alt + H`) via `global-hotkey` crate to instantly engage/disengage tracking without switching active windows.
3. **Windows Autostart & Power Management**:
   - Registry-based autostart toggle (`Software\Microsoft\Windows\CurrentVersion\Run`).
   - Sleep / display turn-off detection (`WM_POWERBROADCAST`): automatically pause camera capture loop to save battery and GPU cycles.
4. **Installer & Bundled Distribution**:
   - Self-contained Inno Setup installer:
     - Installs `HandDesk.exe`, `DirectML.dll`, and `models/*.onnx`.
     - Automatically creates Desktop & Start Menu shortcuts.
     - Registers uninstaller in Windows Programs and Features.

---

## 3. Technology Stack & Key Dependencies

| Component | Selected Technology | Purpose |
| :--- | :--- | :--- |
| **Language** | Rust 2021 Edition (stable) | Memory safety, zero-cost abstractions, deterministic latency |
| **Inference Engine** | `ort` 2.0.0-rc.15 | ONNX Runtime bindings with DirectML EP (GPU acceleration) |
| **Vision Models** | MediaPipe Palm SSD + 21-pt Landmark | Fast 3D joint regression (pre-converted to ONNX) |
| **Camera Driver** | `nokhwa` 0.10 (MSMF backend) | Cross-platform camera abstraction over Windows Media Foundation |
| **Coordinate Smoothing**| One Euro Filter (`crates/filter`) | Real-time adaptive filtering eliminating stationary jitter |
| **UI Framework** | `eframe` 0.31 + `egui` | Immediate-mode GPU GUI renderer with wgpu backend |
| **Thread Concurrency** | `crossbeam-channel` | Lock-free bounded(1) channels with automatic stale frame dropping |
| **Configuration** | `serde` + `toml` + `directories` | Persistent user preferences in `%APPDATA%/HandDesk/config.toml` |
| **Logging & Spans** | `tracing` + `tracing-subscriber` | Structured pipeline stage profiling |
| **OS Interop (Later)** | `windows` (Win32 API) | Synthetic input injection (`SendInput`) and ShellExecute |

---

## 4. Current Milestone Status

```
[====================================>---------------------------------] 50%
Phase 1: Live Visualizer (Complete)
Phase 2: Static Gestures (Next)
Phase 3: Cursor Control (Planned)
Phase 4: Action Bindings (Planned)
Phase 5: Custom Gestures (Planned)
Phase 6: Polish & Ship (Planned)
```

The application is currently running at the end of **Phase 1** with all acceptance criteria satisfied (high FPS, low latency, One Euro smoothing, DirectML acceleration, robust camera reconnects, and standalone execution). Phase 2 can be developed directly inside `crates/gestures` without altering the core pipeline.
