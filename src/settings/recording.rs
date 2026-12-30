use crate::models::error::WayclipError;
#[cfg(feature = "daemon")]
use gstreamer::ClockTime;
use serde::{Deserialize, Serialize};
use std::{
    borrow::Cow,
    fmt::{Display, Formatter},
    str::FromStr,
};
use strum_macros::Display;

const DEFAULT_LENGTH_SECONDS: u64 = 120;
const DEFAULT_RESOLUTION: (u64, u64) = (1920, 1080);
const DEFAULT_VIDEO_CODEC: VideoCodec = VideoCodec::H264(CodecType::Software);
const DEFAULT_FPS: u64 = 30;
const DEFAULT_BITRATE_KBPS: u32 = 15000;
const DEFAULT_AUDIO_CODEC: AudioCodec = AudioCodec::Opus;
const DEFAULT_MICROPHONE_LEVEL: f64 = 0.75;
const DEFAULT_BACKGROUND_LEVEL: f64 = 0.50;
const DEFAULT_MICROPHONE_ENABLED: bool = true;
const DEFAULT_BACKGROUND_ENABLED: bool = true;
const DEFAULT_AUDIO_SAMPLE_RATE: u64 = 48000;
const MIN_RESOLUTION_WIDTH: u64 = 1;
const MAX_RESOLUTION_WIDTH: u64 = 7680;
const MIN_RESOLUTION_HEIGHT: u64 = 1;
const MAX_RESOLUTION_HEIGHT: u64 = 4320;
const MIN_BITRATE_KBPS: u32 = 300;
const MAX_BITRATE_KBPS: u32 = 10000000;
const MIN_AUDIO_LEVEL: f64 = 0.0;
const MAX_AUDIO_LEVEL: f64 = 1.0;
const MIN_FPS: u64 = 1;
const MAX_FPS: u64 = 1000;
const ALLOWED_AUDIO_SAMPLE_RATES_HZ: &[u64] = &[8000, 16000, 22050, 32000, 44100, 48000, 96000];

/// The recording settings for audio & video
#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct RecordingSettings {
    /// Video settings
    pub video: VideoSettings,
    /// Audio settings
    pub audio: AudioSettings,
}

/// Video settings that daemon will follow
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VideoSettings {
    /// Length of clip at which ring buffer will loop
    pub length_seconds: u64,
    /// Resolution at which to record
    pub resolution: Resolution,
    /// Fps at which to record
    pub fps: Fps,
    /// The video codec to use
    pub codec: VideoCodec,
    /// The bitrate at which its recorded
    pub bitrate_kbps: Bitrate,
    /// Mode that will be enforced when capturing frames
    pub capture_mode: CaptureMode,
    /// The upload method that we will use for frames
    pub upload_method: UploadMethod,
}

// TODO: Consider joining this with upload method?
/// Video memory type
#[derive(Clone, Debug, strum_macros::Display)]
pub enum VideoMemoryType {
    /// Invalid/None option; not clean
    None,
    /// DmaBuf, zero-copy
    #[strum(serialize = "memory:DMABuf")]
    DMABuf,
    /// Uses glupload and so on
    #[strum(serialize = "memory:GLMemory")]
    GLMemory,
    /// Uses cudaupload and so on
    #[strum(serialize = "memory:CUDAMemory")]
    CUDAMemory,
    /// Not tested yet.
    #[strum(serialize = "memory:VAMemory")]
    VAMemory,
}

/// The upload method that we will use for frames
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default, Display)]
pub enum UploadMethod {
    /// No need to upload.
    Direct,
    /// We will use the `cudaupload` elements
    Cuda,
    /// We will use the `glupload` elements
    #[default]
    Gl,
}

impl FromStr for UploadMethod {
    type Err = WayclipError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s.trim().to_lowercase().as_str() {
            "direct" => Ok(Self::Direct),
            "cuda" => Ok(Self::Cuda),
            "gl" => Ok(Self::Gl),
            _ => Err(WayclipError::Validation("Invalid upload method".into())),
        }
    }
}

impl UploadMethod {
    /// This will return the two gstreamer elements that have to be present to use the upload
    /// method.
    pub fn get_gstreamer_elements(&self) -> [&str; 2] {
        match self {
            Self::Cuda => ["cudaupload", "cudaconvertscale"],
            Self::Gl => ["glupload", "glcolorconvert"],
            Self::Direct => ["", ""],
        }
    }

    /// Method to access the memory type that is used for the frames
    pub fn get_memory_type(&self) -> VideoMemoryType {
        match self {
            Self::Direct => VideoMemoryType::None,
            Self::Cuda => VideoMemoryType::CUDAMemory,
            Self::Gl => VideoMemoryType::GLMemory,
        }
    }
}

/// Mode that will be enforced when capturing frames
#[derive(Serialize, Deserialize, Clone, Copy, Debug, PartialEq, Eq, Default, Display)]
pub enum CaptureMode {
    #[default]
    /// Offers zero-copy efficiency
    DMABuf,
    /// Copies frames into system memory
    SysMemory,
}

impl FromStr for CaptureMode {
    type Err = WayclipError;

    fn from_str(s: &str) -> Result<Self, Self::Err> {
        match s
            .trim()
            .to_lowercase()
            .replace("-", "")
            .replace("_", "")
            .as_str()
        {
            "dmabuf" => Ok(Self::DMABuf),
            "sysmemory" => Ok(Self::SysMemory),
            _ => Err(WayclipError::Validation("Invalid capture mode".into())),
        }
    }
}

impl VideoSettings {
    /// A small method to convert the stored value of length in seconds direcrly into a gstreamer
    /// ClockTime object
    /// It is now also feature locked as I dont think this shall be ever used outside of daemon (?)
    #[cfg(feature = "daemon")]
    pub fn get_max_duration(&self) -> ClockTime {
        ClockTime::from_seconds(self.length_seconds)
    }
}

impl Default for VideoSettings {
    fn default() -> Self {
        Self {
            length_seconds: DEFAULT_LENGTH_SECONDS,
            resolution: Resolution::default(),
            fps: Fps::default(),
            codec: VideoCodec::default(),
            bitrate_kbps: Bitrate::default(),
            capture_mode: CaptureMode::default(),
            upload_method: UploadMethod::default(),
        }
    }
}

/// Wrapper for FPS
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Fps(pub u64);

impl Default for Fps {
    fn default() -> Self {
        Self(DEFAULT_FPS)
    }
}

impl FromStr for Fps {
    type Err = WayclipError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let fps: u64 = s.parse()?;
        if !(MIN_FPS..=MAX_FPS).contains(&fps) {
            return Err(WayclipError::Validation(
                format!(
                    "Fps must be within the range {} to {} FPS",
                    MIN_FPS, MAX_FPS
                )
                .into(),
            ));
        }

        Ok(Self(fps))
    }
}

impl Display for Fps {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}fps", self.0)
    }
}

/// Wrapper for resolution
#[allow(missing_docs)]
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Resolution {
    pub width: u64,
    pub height: u64,
}

impl Resolution {
    /// Method to form struct from any unsgined integer tuple
    pub fn from_tuple<U>(tuple: (U, U)) -> Self
    where
        U: Into<u64>,
    {
        Self {
            width: tuple.0.into(),
            height: tuple.1.into(),
        }
    }

    /// Format the struct to a tuple
    pub fn to_tuple(&self) -> (u64, u64) {
        (self.width, self.height)
    }
}

impl Default for Resolution {
    fn default() -> Self {
        Self {
            width: DEFAULT_RESOLUTION.0,
            height: DEFAULT_RESOLUTION.1,
        }
    }
}

impl FromStr for Resolution {
    type Err = WayclipError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let parts: Vec<&str> = s.split('x').collect();
        if parts.len() != 2 {
            return Err(WayclipError::Validation(
                "Resolution must be in 'WIDTHxHEIGHT' format (e.g. 1920x1080)".into(),
            ));
        }

        let width = parts[0]
            .parse()
            .map_err(|_| WayclipError::Validation("Invalid resolution width".into()))?;
        let height = parts[1]
            .parse()
            .map_err(|_| WayclipError::Validation("Invalid resolution height".into()))?;

        if width < MIN_RESOLUTION_WIDTH
            || height < MIN_RESOLUTION_HEIGHT
            || width > MAX_RESOLUTION_WIDTH
            || height > MAX_RESOLUTION_HEIGHT
        {
            return Err(WayclipError::Validation(
                format!(
                    "Resolution must be within the range {}x{} and {}x{} pixels",
                    MIN_RESOLUTION_WIDTH,
                    MIN_RESOLUTION_HEIGHT,
                    MAX_RESOLUTION_WIDTH,
                    MAX_RESOLUTION_HEIGHT
                )
                .into(),
            ));
        }

        Ok(Self { width, height })
    }
}

impl Display for Resolution {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}x{}", self.width, self.height)
    }
}

/// Wrapper around bitrate
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Bitrate(pub u32);

impl Default for Bitrate {
    fn default() -> Self {
        Self(DEFAULT_BITRATE_KBPS)
    }
}

impl FromStr for Bitrate {
    type Err = WayclipError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let kbps: u32 = s.parse()?;

        if !(MIN_BITRATE_KBPS..=MAX_BITRATE_KBPS).contains(&kbps) {
            return Err(WayclipError::Validation(
                format!(
                    "Bitrate value must be within the range {} to {} kbps",
                    MIN_BITRATE_KBPS, MAX_BITRATE_KBPS
                )
                .into(),
            ));
        }

        Ok(Self(kbps))
    }
}

impl Display for Bitrate {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}kbps", self.0)
    }
}

/// The video codec type that is used
#[derive(Debug, Clone, Serialize, Deserialize, Eq, PartialEq)]
pub enum CodecType {
    /// Requires proprietary drivers and some gstreamer package
    /// <https://gstreamer.freedesktop.org/documentation/nvcodec/index.html>
    NVIDIA,
    /// Requires libva and supported driver
    VAAPI,
    /// One of the gstreamer-packages has it
    Software,
}

impl std::fmt::Display for CodecType {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            CodecType::NVIDIA => write!(f, "nvidia"),
            CodecType::Software => write!(f, "software"),
            CodecType::VAAPI => write!(f, "vaapi"),
        }
    }
}

impl FromStr for CodecType {
    type Err = WayclipError;
    fn from_str(s: &str) -> Result<Self, WayclipError> {
        match s.to_lowercase().as_str() {
            "nvidia" | "nv" => Ok(CodecType::NVIDIA),
            "vaapi" => Ok(CodecType::VAAPI),
            "software" | "sw" => Ok(CodecType::Software),
            _ => Err(WayclipError::Validation("Invalid codec type".into())),
        }
    }
}

/// The video codec to be used
/// Each codec also contains a codec type (NV/VAAPI/Software)
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum VideoCodec {
    /// h264 (best)
    H264(CodecType),
    /// h265
    H265(CodecType),
    /// av1
    AV1(CodecType),
}

/// We now dynamically select VideoCodec based on feature and gstreamer packages that are available
impl Default for VideoCodec {
    fn default() -> Self {
        #[cfg(feature = "daemon")]
        {
            Self::detect()
        }
        #[cfg(not(feature = "daemon"))]
        {
            DEFAULT_VIDEO_CODEC
        }
    }
}

impl FromStr for VideoCodec {
    type Err = WayclipError;
    fn from_str(s: &str) -> Result<Self, WayclipError> {
        let (codec_name, codec_ty) = s
            .split_once(':')
            .ok_or_else(|| WayclipError::Validation("Expected format is <codec>:<type>".into()))?;
        let codec_type = codec_ty.parse()?;
        match codec_name.to_lowercase().as_str() {
            "h264" => Ok(VideoCodec::H264(codec_type)),
            "h265" => Ok(VideoCodec::H265(codec_type)),
            "av1" => Ok(VideoCodec::AV1(codec_type)),
            _ => Err(WayclipError::Validation("Invalid codec name".into())),
        }
    }
}

impl std::fmt::Display for VideoCodec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            VideoCodec::AV1(codec_type) => {
                write!(f, "av1:{codec_type}")
            }
            VideoCodec::H265(codec_type) => {
                write!(f, "h265:{codec_type}")
            }
            VideoCodec::H264(codec_type) => {
                write!(f, "h264:{codec_type}")
            }
        }
    }
}

impl VideoCodec {
    /// Automatically detect the suitable VideoCodec
    #[cfg(feature = "daemon")]
    pub fn detect() -> Self {
        if gstreamer::init().is_err() {
            return DEFAULT_VIDEO_CODEC;
        }

        let codecs = [
            Self::H264(CodecType::NVIDIA),
            Self::H264(CodecType::VAAPI),
            Self::H264(CodecType::Software),
        ];

        codecs
            .into_iter()
            .find(|codec| gstreamer::ElementFactory::find(codec.get_encoder().as_ref()).is_some())
            .unwrap_or(DEFAULT_VIDEO_CODEC)
    }

    /// Get the gstreamer parser element
    pub fn get_parser(&self) -> Cow<'static, str> {
        match self {
            VideoCodec::H264(_) => "h264parse",
            VideoCodec::H265(_) => "h265parse",
            VideoCodec::AV1(_) => "av1parse",
        }
        .into()
    }

    /// Get the inner codec (backend) type
    pub fn get_backend(&self) -> &CodecType {
        match self {
            VideoCodec::H264(t) | VideoCodec::H265(t) | VideoCodec::AV1(t) => t,
        }
    }

    /// Get the gstreamer encoder element
    pub fn get_encoder(&self) -> Cow<'static, str> {
        match self {
            // https://gstreamer.freedesktop.org/documentation/nvcodec/nvh264enc.html?gi-language=rust
            VideoCodec::H264(CodecType::NVIDIA) => "nvh264enc",
            // https://gstreamer.freedesktop.org/documentation/nvcodec/nvh265enc.html?gi-language=rust
            VideoCodec::H265(CodecType::NVIDIA) => "nvh265enc",
            // https://gstreamer.freedesktop.org/documentation/nvcodec/nvav1enc.html?gi-language=rust
            VideoCodec::AV1(CodecType::NVIDIA) => "nvav1enc",

            // https://gstreamer.freedesktop.org/documentation/va/vah264enc.html?gi-language=rust
            VideoCodec::H264(CodecType::VAAPI) => "vah264enc",
            // https://gstreamer.freedesktop.org/documentation/va/vah265enc.html?gi-language=rust
            VideoCodec::H265(CodecType::VAAPI) => "vah265enc",
            // https://gstreamer.freedesktop.org/documentation/va/vaav1enc.html?gi-language=rust
            VideoCodec::AV1(CodecType::VAAPI) => "vaav1enc",

            // https://gstreamer.freedesktop.org/documentation/x264/index.html?gi-language=rust
            VideoCodec::H264(CodecType::Software) => "x264enc",
            // https://gstreamer.freedesktop.org/documentation/x265/index.html?gi-language=rust
            VideoCodec::H265(CodecType::Software) => "x265enc",
            // https://gstreamer.freedesktop.org/documentation/aom/av1enc.html?gi-language=rust
            VideoCodec::AV1(CodecType::Software) => "av1enc",
        }
        .into()
    }
}

/// Audio settings daemonw ill use
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioSettings {
    /// The sample rate, in Hz
    pub sample_rate_hz: SampleRate,
    /// The audio codec to use
    pub codec: AudioCodec,
    /// The pipewire microphone information
    pub microphone: AudioNode,
    /// The pipewire background information
    pub background: AudioNode,
}

impl Default for AudioSettings {
    fn default() -> Self {
        // On startup -> empty strings
        // When pipewire comes to life -> replace
        Self {
            sample_rate_hz: SampleRate::default(),
            codec: DEFAULT_AUDIO_CODEC,
            microphone: AudioNode::new(
                String::new(),
                AudioLevel(DEFAULT_MICROPHONE_LEVEL),
                DEFAULT_MICROPHONE_ENABLED,
            ),
            background: AudioNode::new(
                String::new(),
                AudioLevel(DEFAULT_BACKGROUND_LEVEL),
                DEFAULT_BACKGROUND_ENABLED,
            ),
        }
    }
}

/// Wrapper around audio sample rate
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SampleRate(pub u64);

impl Default for SampleRate {
    fn default() -> Self {
        Self(DEFAULT_AUDIO_SAMPLE_RATE)
    }
}

impl FromStr for SampleRate {
    type Err = WayclipError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let hz: u64 = s.parse()?;

        if !ALLOWED_AUDIO_SAMPLE_RATES_HZ.contains(&hz) {
            return Err(WayclipError::Validation(
                format!(
                    "The audio sample rate may only be one of the following: {:?}",
                    ALLOWED_AUDIO_SAMPLE_RATES_HZ
                )
                .into(),
            ));
        }

        Ok(Self(hz))
    }
}

impl Display for SampleRate {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}hz", self.0)
    }
}

/// Inforatiom about a single node
/// Data about node_name collected from pipewire
/// P.S. Just realising this should not be the case, since this is shared module, and pipewire not
/// available on windows...
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioNode {
    /// The level in range of 0.0-1.0
    pub level: AudioLevel,
    /// The pipewire node name
    pub node_name: String,
    /// If the node is enabled
    pub enabled: bool,
}

impl AudioNode {
    /// Create new node
    pub fn new(node_name: String, level: AudioLevel, enabled: bool) -> Self {
        Self {
            level,
            node_name,
            enabled,
        }
    }
}

/// AudioLevel wrapper
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AudioLevel(pub f64);

impl FromStr for AudioLevel {
    type Err = WayclipError;
    fn from_str(s: &str) -> Result<Self, Self::Err> {
        let level: f64 = s.parse()?;

        if !(MIN_AUDIO_LEVEL..=MAX_AUDIO_LEVEL).contains(&level) {
            return Err(WayclipError::Validation(
                format!(
                    "The audio level must be within the range {} to {}",
                    MIN_AUDIO_LEVEL, MAX_AUDIO_LEVEL
                )
                .into(),
            ));
        }

        Ok(Self(level))
    }
}

impl Display for AudioLevel {
    fn fmt(&self, f: &mut Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// The audio codec to be used
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub enum AudioCodec {
    /// Opus
    Opus,
    /// AAC
    AAC,
    /// MP3
    MP3,
}

impl FromStr for AudioCodec {
    type Err = WayclipError;
    fn from_str(s: &str) -> Result<Self, WayclipError> {
        match s.to_lowercase().as_str() {
            "opus" => Ok(AudioCodec::Opus),
            "aac" => Ok(AudioCodec::AAC),
            "mp3" => Ok(AudioCodec::MP3),
            _ => Err(WayclipError::Validation("Invalid codec type".into())),
        }
    }
}

impl std::fmt::Display for AudioCodec {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        let s = match self {
            AudioCodec::Opus => "opus",
            AudioCodec::MP3 => "mp3",
            AudioCodec::AAC => "aac",
        };

        write!(f, "{s}")
    }
}

impl AudioCodec {
    /// Get the gstreamer encoder element
    pub fn get_encoder(&self) -> Cow<'static, str> {
        match self {
            AudioCodec::Opus => "opusenc",
            AudioCodec::AAC => "avenc_aac",
            AudioCodec::MP3 => "lamemp3enc",
        }
        .into()
    }

    /// Get the gstreamer parser element
    pub fn get_parser(&self) -> Cow<'static, str> {
        match self {
            AudioCodec::Opus => "opusparse",
            AudioCodec::AAC => "aacparse",
            AudioCodec::MP3 => "mpegaudioparse",
        }
        .into()
    }
}
