use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    Auto,
    English,
    ChineseSimplified,
    ChineseTraditional,
    Japanese,
    Korean,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Lang {
    English,
    Chinese,
    ChineseTraditional,
    Japanese,
    Korean,
}

impl Language {
    pub const ALL: [Self; 6] = [
        Self::Auto,
        Self::English,
        Self::ChineseSimplified,
        Self::ChineseTraditional,
        Self::Japanese,
        Self::Korean,
    ];

    pub fn key(self) -> &'static str {
        match self {
            Self::Auto => "language-auto",
            Self::English => "language-en",
            Self::ChineseSimplified => "language-zh-cn",
            Self::ChineseTraditional => "language-zh-tw",
            Self::Japanese => "language-ja",
            Self::Korean => "language-ko",
        }
    }

    pub fn resolve(self) -> Lang {
        match self {
            Self::Auto => resolve_locale(sys_locale::get_locale().as_deref()),
            Self::English => Lang::English,
            Self::ChineseSimplified => Lang::Chinese,
            Self::ChineseTraditional => Lang::ChineseTraditional,
            Self::Japanese => Lang::Japanese,
            Self::Korean => Lang::Korean,
        }
    }

    pub fn native_label(self) -> &'static str {
        match self {
            Self::Auto => "System",
            Self::English => "English",
            Self::ChineseSimplified => "简体中文",
            Self::ChineseTraditional => "繁體中文",
            Self::Japanese => "日本語",
            Self::Korean => "한국어",
        }
    }

    pub fn label(self, ui: Lang) -> &'static str {
        match self {
            Self::Auto => tr(ui, "跟随系统", "Follow System"),
            Self::English => tr(ui, "英文", "English"),
            Self::ChineseSimplified => tr(ui, "简体中文", "Simplified Chinese"),
            Self::ChineseTraditional => tr(ui, "繁體中文", "Traditional Chinese"),
            Self::Japanese => tr(ui, "日文", "Japanese"),
            Self::Korean => tr(ui, "韩文", "Korean"),
        }
    }
}

pub fn tr(ui: Lang, chinese: &'static str, english: &'static str) -> &'static str {
    match ui {
        Lang::English => english,
        Lang::Chinese => chinese,
        Lang::ChineseTraditional => localized(ui, english).unwrap_or(chinese),
        Lang::Japanese | Lang::Korean => localized(ui, english).unwrap_or(english),
    }
}

fn localized(ui: Lang, english: &str) -> Option<&'static str> {
    TRANSLATIONS
        .iter()
        .find(|entry| entry.english == english)
        .map(|entry| match ui {
            Lang::ChineseTraditional => entry.traditional,
            Lang::Japanese => entry.japanese,
            Lang::Korean => entry.korean,
            Lang::English | Lang::Chinese => unreachable!(),
        })
}

/// Dynamic status messages that need a localized prefix around runtime detail text.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetailMessage {
    UpdateCheckFailed,
    ModelImported,
    ModelImportFailed,
    ModelDeleted,
    ModelDeleteFailed,
    AutostartMigrationFailed,
    LegacyMigrationFailed,
    CustomModelMigrationFailed,
}

pub fn detail_message(lang: Lang, kind: DetailMessage, detail: &str) -> String {
    match kind {
        DetailMessage::UpdateCheckFailed => match lang {
            Lang::Chinese => format!("更新检查失败：{detail}"),
            Lang::English => format!("Update check failed: {detail}"),
            Lang::ChineseTraditional => format!("檢查更新失敗：{detail}"),
            Lang::Japanese => format!("アップデートの確認に失敗しました：{detail}"),
            Lang::Korean => format!("업데이트 확인 실패: {detail}"),
        },
        DetailMessage::ModelImported => match lang {
            Lang::Chinese => format!("已导入：{detail}"),
            Lang::English => format!("Imported: {detail}"),
            Lang::ChineseTraditional => format!("已匯入：{detail}"),
            Lang::Japanese => format!("インポートしました：{detail}"),
            Lang::Korean => format!("가져왔습니다: {detail}"),
        },
        DetailMessage::ModelImportFailed => match lang {
            Lang::Chinese => format!("导入失败：{detail}"),
            Lang::English => format!("Import failed: {detail}"),
            Lang::ChineseTraditional => format!("匯入失敗：{detail}"),
            Lang::Japanese => format!("インポートに失敗しました：{detail}"),
            Lang::Korean => format!("가져오기 실패: {detail}"),
        },
        DetailMessage::ModelDeleted => match lang {
            Lang::Chinese => format!("已删除：{detail}"),
            Lang::English => format!("Deleted: {detail}"),
            Lang::ChineseTraditional => format!("已刪除：{detail}"),
            Lang::Japanese => format!("削除しました：{detail}"),
            Lang::Korean => format!("삭제했습니다: {detail}"),
        },
        DetailMessage::ModelDeleteFailed => match lang {
            Lang::Chinese => format!("删除失败：{detail}"),
            Lang::English => format!("Delete failed: {detail}"),
            Lang::ChineseTraditional => format!("刪除失敗：{detail}"),
            Lang::Japanese => format!("削除に失敗しました：{detail}"),
            Lang::Korean => format!("삭제 실패: {detail}"),
        },
        DetailMessage::AutostartMigrationFailed => match lang {
            Lang::Chinese => format!("；开机自启迁移失败：{detail}"),
            Lang::English => format!("; launch-at-login migration failed: {detail}"),
            Lang::ChineseTraditional => format!("；開機自啟動遷移失敗：{detail}"),
            Lang::Japanese => format!("；ログイン時の自動起動の移行に失敗しました：{detail}"),
            Lang::Korean => format!("; 로그인 시 자동 실행 마이그레이션 실패: {detail}"),
        },
        DetailMessage::LegacyMigrationFailed => match lang {
            Lang::Chinese => format!("上一代迁移失败：{detail}"),
            Lang::English => format!("Legacy migration failed: {detail}"),
            Lang::ChineseTraditional => format!("上一代遷移失敗：{detail}"),
            Lang::Japanese => format!("旧バージョンからの移行に失敗しました：{detail}"),
            Lang::Korean => format!("이전 버전 마이그레이션 실패: {detail}"),
        },
        DetailMessage::CustomModelMigrationFailed => match lang {
            Lang::Chinese => format!("当前自定义模型未能迁移：{detail}"),
            Lang::English => format!("The current custom model could not be migrated: {detail}"),
            Lang::ChineseTraditional => format!("目前的自訂模型未能遷移：{detail}"),
            Lang::Japanese => format!("現在のカスタムモデルを移行できませんでした：{detail}"),
            Lang::Korean => {
                format!("현재 사용자 지정 모델을 마이그레이션하지 못했습니다: {detail}")
            }
        },
    }
}

fn resolve_locale(locale: Option<&str>) -> Lang {
    let Some(locale) = locale.map(|value| value.to_ascii_lowercase().replace('_', "-")) else {
        return Lang::English;
    };
    if locale.starts_with("zh") {
        if locale.contains("hant")
            || locale.starts_with("zh-tw")
            || locale.starts_with("zh-hk")
            || locale.starts_with("zh-mo")
        {
            Lang::ChineseTraditional
        } else {
            Lang::Chinese
        }
    } else if locale.starts_with("ja") {
        Lang::Japanese
    } else if locale.starts_with("ko") {
        Lang::Korean
    } else {
        Lang::English
    }
}

struct Translation {
    english: &'static str,
    traditional: &'static str,
    japanese: &'static str,
    korean: &'static str,
}

macro_rules! translations {
    ($($english:literal => ($traditional:literal, $japanese:literal, $korean:literal)),* $(,)?) => {
        const TRANSLATIONS: &[Translation] = &[
            $(Translation {
                english: $english,
                traditional: $traditional,
                japanese: $japanese,
                korean: $korean,
            }),*
        ];
    };
}

// Keep this table hand-written. Before changing an entry, review the surrounding UI
// context and keep terminology consistent across Traditional Chinese, Japanese, and Korean.
// Do not replace these strings with unedited machine-translated output.
translations! {
    "; launch at login disabled" => ("；登入時自動啟動已關閉", "; ログイン時の自動起動を無効にしました", "; 로그인 시 자동 실행이 꺼졌습니다"),
    "; launch at login enabled" => ("；登入時自動啟動已開啟", "; ログイン時の自動起動を有効にしました", "; 로그인 시 자동 실행이 켜졌습니다"),
    "A new version is available" => ("有新版本可用", "新しいバージョンがあります", "새 버전이 있습니다"),
    "Administrator startup was changed to current-user startup" => ("管理員登入時自動啟動已改為目前使用者的登入時自動啟動", "管理者の自動起動を現在のユーザーの自動起動に変更しました", "관리자 자동 실행이 현재 사용자 자동 실행으로 변경되었습니다"),
    "Always on Top" => ("始終置頂", "常に最前面", "항상 위"),
    "Appearance" => ("外觀與模型", "外観とモデル", "외형 및 모델"),
    "Appearance & Models" => ("外觀與模型", "外観とモデル", "외형 및 모델"),
    "Auto" => ("自動", "自動", "자동"),
    "Auto model" => ("自動選擇模型", "自動モデル", "자동 모델"),
    "Automatically Check for Updates" => ("自動檢查更新", "アップデートを自動確認", "업데이트 자동 확인"),
    "Behavior" => ("互動行為", "動作", "동작"),
    "BongoCat - Desktop Pet" => ("BongoCat - 桌面寵物", "BongoCat - デスクトップペット", "BongoCat - 데스크톱 펫"),
    "BongoCat Settings" => ("BongoCat 設定", "BongoCat 設定", "BongoCat 설정"),
    "CPU Budget" => ("CPU 預算", "CPU 予算", "CPU 예산"),
    "CPU and GPU budgets cap pixel throughput and participate in frame-time adaptation. GPU budgeting does not depend on vendor driver APIs." => ("CPU 與 GPU 預算會限制像素處理量，並用於調整影格時間；GPU 預算不依賴廠商驅動程式 API。", "CPU と GPU の予算はピクセル処理量を制限し、フレーム時間の調整にも使われます。GPU 予算はベンダードライバー API に依存しません。", "CPU 및 GPU 예산은 픽셀 처리량을 제한하고 프레임 시간 조정에 반영됩니다. GPU 예산은 공급업체 드라이버 API에 의존하지 않습니다."),
    "Cat Size" => ("貓咪大小", "猫のサイズ", "고양이 크기"),
    "Check for Updates" => ("檢查更新", "アップデートを確認", "업데이트 확인"),
    "Check for updates on startup; mainland China uses the mirror automatically" => ("啟動時檢查新版本；中國大陸會自動使用鏡像", "起動時に新しいバージョンを確認します。中国本土ではミラーを自動的に使用します", "시작 시 새 버전을 확인합니다. 중국 본토에서는 미러를 자동으로 사용합니다"),
    "Checking for updates…" => ("正在檢查更新…", "アップデートを確認中…", "업데이트 확인 중…"),
    "China mirror" => ("中國鏡像", "中国ミラー", "중국 미러"),
    "Choose models and tune size, opacity, and rendering performance." => ("選擇桌面寵物模型，調整顯示尺寸、透明度與渲染效能。", "デスクトップペットのモデルを選択し、表示サイズ、透明度、描画性能を調整します。", "데스크톱 펫 모델을 선택하고 표시 크기, 불투명도, 렌더링 성능을 조정합니다."),
    "Clear Statistics" => ("清除統計", "統計をクリア", "통계 지우기"),
    "Configure movement, topmost mode, hover fade, and idle hiding." => ("設定移動、置頂、滑鼠淡出與待機隱藏方式。", "移動、最前面表示、ホバー時のフェード、アイドル時の非表示を設定します。", "이동, 항상 위 표시, 마우스 오버 페이드, 대기 중 숨기기를 설정합니다."),
    "Control keyboard, mouse, and gamepad feedback independently." => ("分別控制鍵盤、滑鼠與手把回饋。", "キーボード、マウス、ゲームパッドの反応を個別に制御します。", "키보드, 마우스, 게임패드 반응을 개별적으로 제어합니다."),
    "Converting model…" => ("正在轉換模型…", "モデルを変換中…", "모델 변환 중…"),
    "Ctrl+Alt+B Settings · K/M/G Input · T Topmost · H Cat" => ("Ctrl+Alt+B 設定 · K/M/G 輸入 · T 置頂 · H 貓咪", "Ctrl+Alt+B 設定 · K/M/G 入力 · T 最前面 · H 猫", "Ctrl+Alt+B 설정 · K/M/G 입력 · T 항상 위 · H 고양이"),
    "Current input" => ("目前輸入", "現在の入力", "현재 입력"),
    "Custom" => ("自訂", "カスタム", "사용자 지정"),
    "Custom model" => ("自訂模型", "カスタムモデル", "사용자 지정 모델"),
    "Desktop Pet Window" => ("桌面寵物視窗", "デスクトップペットウィンドウ", "데스크톱 펫 창"),
    "Disable mouse click-through to drag and position the cat" => ("關閉滑鼠穿透，可拖曳貓咪調整位置", "マウスのクリック透過を無効にして猫をドラッグし、位置を調整します", "마우스 클릭 통과를 끄고 고양이를 드래그하여 위치를 조정합니다"),
    "Disabled by default; when enabled, focused control text is used for counting and processed only in memory" => ("預設關閉；開啟後會讀取焦點控制項文字用於計數，且僅在記憶體中處理", "既定ではオフです。オンにするとフォーカス中のコントロールのテキストを読み取り、メモリ内だけで文字数を処理します", "기본적으로 꺼져 있습니다. 켜면 포커스된 컨트롤의 텍스트를 읽어 문자 수만 계산하며 메모리에서만 처리합니다"),
    "Done" => ("完成", "完了", "완료"),
    "Download Update" => ("下載更新", "アップデートをダウンロード", "업데이트 다운로드"),
    "Drag Cat" => ("拖曳貓咪", "猫をドラッグ", "고양이 드래그"),
    "Drive matching gestures from buttons and sticks" => ("按鍵與搖桿會帶動對應手勢", "ボタンとスティックで対応する手の動きを再現します", "버튼과 스틱으로 해당 손동작을 재생합니다"),
    "Drive the paws from clicks and wheel input" => ("點擊或滾輪輸入會帶動貓爪", "クリックやホイール入力で猫の手を動かします", "클릭 및 휠 입력으로 고양이 앞발을 움직입니다"),
    "Drive the typing gesture from key presses" => ("按下按鍵時帶動打字手勢", "キー入力に合わせてタイピングの動きを再現します", "키 입력에 맞춰 타이핑 동작을 움직입니다"),
    "Editing" => ("正在編輯", "編集中", "편집 중"),
    "Enable Typing Statistics" => ("啟用打字統計", "タイピング統計を有効にする", "타이핑 통계 켜기"),
    "Fade Duration" => ("淡出時長", "フェード時間", "페이드 시간"),
    "Fade on Hover" => ("滑鼠移入時淡出", "マウスを重ねるとフェード", "마우스를 올리면 흐려짐"),
    "Flip the cat, background, and key layers horizontally" => ("貓咪、背景與按鍵圖層一起左右翻轉", "猫、背景、キー画像レイヤーを左右反転", "고양이, 배경, 키 레이어를 좌우로 뒤집기"),
    "Flip the cat, background, and key layers vertically" => ("貓咪、背景與按鍵圖層一起上下翻轉", "猫、背景、キー画像レイヤーを上下反転", "고양이, 배경, 키 레이어를 상하로 뒤집기"),
    "Follow System" => ("跟隨系統", "システムに従う", "시스템 설정 따르기"),
    "Frame Rate Limit" => ("影格率上限", "フレームレート上限", "프레임률 제한"),
    "GPU Budget" => ("GPU 預算", "GPU 予算", "GPU 예산"),
    "Gamepad" => ("手把", "ゲームパッド", "게임패드"),
    "Gamepad Response" => ("手把回應", "ゲームパッドの反応", "게임패드 반응"),
    "Gamepad Stick Dead Zone" => ("手把搖桿死區", "ゲームパッドスティックのデッドゾーン", "게임패드 스틱 데드존"),
    "Gamepad model" => ("手把模型", "ゲームパッドモデル", "게임패드 모델"),
    "GitHub direct" => ("GitHub 直連", "GitHub 直結", "GitHub 직접 연결"),
    "Global mouse tracking stops when both mouse input and hover fade are disabled." => ("關閉滑鼠輸入與懸停淡出後，程式不再追蹤全域滑鼠移動。", "マウス入力とホバーフェードの両方をオフにすると、グローバルなマウス追跡を停止します。", "마우스 입력과 마우스 오버 페이드를 모두 끄면 전역 마우스 추적을 중지합니다."),
    "Hide Cat" => ("隱藏貓咪", "猫を隠す", "고양이 숨기기"),
    "Hide When Idle" => ("無操作時隱藏", "アイドル時に隠す", "유휴 시 숨기기"),
    "Horizontal Mirror" => ("水平鏡像", "左右反転", "좌우 반전"),
    "Hover Opacity" => ("滑鼠移入時的不透明度", "マウスを重ねたときの不透明度", "마우스 오버 시 불투명도"),
    "Idle" => ("待機", "アイドル", "대기"),
    "Idle Hiding" => ("待機隱藏", "アイドル時に隠す", "대기 중 숨기기"),
    "Import BongoCat / Live2D Model" => ("匯入 BongoCat / Live2D 模型", "BongoCat / Live2D モデルをインポート", "BongoCat / Live2D 모델 가져오기"),
    "Import Model…" => ("匯入模型…", "モデルをインポート…", "모델 가져오기…"),
    "Importing…" => ("匯入中…", "インポート中…", "가져오는 중…"),
    "Imported Models" => ("已匯入模型", "インポート済みモデル", "가져온 모델"),
    "Imported model" => ("已匯入的模型", "インポートしたモデル", "가져온 모델"),
    "No imported models yet. Imported models appear here for switching and deletion." => ("還沒有匯入模型。匯入後會在這裡管理、切換和刪除。", "インポート済みモデルはまだありません。ここで切り替えと削除ができます。", "아직 가져온 모델이 없습니다. 가져온 모델은 여기에서 전환하고 삭제할 수 있습니다."),
    "Selected" => ("使用中", "使用中", "사용 중"),
    "Use" => ("使用", "使用", "사용"),
    "Delete" => ("刪除", "削除", "삭제"),
    "Confirm" => ("確認", "確認", "확인"),
    "Click Delete again to confirm" => ("再次點擊「刪除」以確認", "削除をもう一度クリックして確認", "삭제를 한 번 더 클릭하여 확인"),
    "Input Devices" => ("輸入裝置", "入力デバイス", "입력 장치"),
    "Input Sources" => ("輸入來源", "入力ソース", "입력 소스"),
    "Invert Mouse X Axis" => ("滑鼠 X 軸反向", "マウス X 軸を反転", "마우스 X축 반전"),
    "Invert Mouse Y Axis" => ("滑鼠 Y 軸反向", "マウス Y 軸を反転", "마우스 Y축 반전"),
    "Keep the cat above other windows; shortcut Ctrl+Alt+T" => ("讓貓咪保持在其他視窗上方，快速鍵 Ctrl+Alt+T", "猫を他のウィンドウより前面に表示します。ショートカット Ctrl+Alt+T", "고양이를 다른 창 위에 유지합니다. 단축키 Ctrl+Alt+T"),
    "Key Feedback" => ("按鍵回饋", "キー入力の反応", "키 입력 반응"),
    "Keyboard" => ("鍵盤", "キーボード", "키보드"),
    "Keyboard Response" => ("鍵盤回應", "キーボードの反応", "키보드 반응"),
    "Keyboard model" => ("鍵盤模型", "キーボードモデル", "키보드 모델"),
    "Keyboard, mouse, or gamepad activity wakes the cat immediately" => ("鍵盤、滑鼠或手把活動會立即喚醒貓咪", "キーボード、マウス、ゲームパッドの操作で猫がすぐに起きます", "키보드, 마우스 또는 게임패드 활동 시 고양이가 즉시 깨어납니다"),
    "Language" => ("語言", "言語", "언어"),
    "Launch at Login" => ("登入時自動啟動", "ログイン時に起動", "로그인 시 실행"),
    "Launch at login is unavailable in Portable Mode" => ("可攜模式不支援登入時自動啟動", "ポータブルモードではログイン時の起動を利用できません", "포터블 모드에서는 로그인 시 실행을 사용할 수 없습니다"),
    "Legacy BongoCat data detected; use the button above to migrate" => ("偵測到上一代 BongoCat 資料，點擊上方按鈕遷移", "以前の BongoCat データを検出しました。上のボタンから移行してください", "이전 BongoCat 데이터를 감지했습니다. 위 버튼을 눌러 마이그레이션하세요"),
    "Legacy migration is complete; run again to overwrite current settings" => ("上一代遷移已完成，可再次執行以覆寫目前設定", "以前のバージョンからの移行は完了しています。再実行すると現在の設定を上書きします", "이전 버전 마이그레이션이 완료되었습니다. 다시 실행하면 현재 설정을 덮어씁니다"),
    "Lower the frame rate or render quality to reduce CPU and GPU usage; idle frames are not redrawn continuously." => ("降低影格率或渲染品質可減少 CPU 與 GPU 使用率；閒置時不會持續重繪。", "フレームレートや描画品質を下げると CPU と GPU の使用量を削減できます。アイドル時は継続的に再描画しません。", "프레임률이나 렌더링 품질을 낮추면 CPU 및 GPU 사용량을 줄일 수 있습니다. 대기 중에는 계속 다시 그리지 않습니다."),
    "Manage startup, updates, the local action API, legacy migration, and configuration files." => ("管理開機啟動、更新、本機動作 API、舊版遷移與設定檔。", "起動、アップデート、ローカル動作 API、旧バージョンからの移行、設定ファイルを管理します。", "시작, 업데이트, 로컬 동작 API, 이전 버전 마이그레이션 및 설정 파일을 관리합니다."),
    "Memory Budget" => ("記憶體預算", "メモリ予算", "메모리 예산"),
    "Migrate from Legacy BongoCat" => ("從上一代 BongoCat 遷移", "以前の BongoCat から移行", "이전 BongoCat에서 마이그레이션"),
    "Migration & Storage" => ("遷移與儲存", "移行と保存", "마이그레이션 및 저장"),
    "Model Source" => ("模型來源", "モデル選択", "모델 선택"),
    "Model thumbnails and behavior overrides must be set again in the new version" => ("模型縮圖與行為覆寫需在新版重新設定", "モデルのサムネイルと動作の上書きは新しいバージョンで再設定してください", "모델 썸네일과 동작 재정의는 새 버전에서 다시 설정해야 합니다"),
    "Model import thread ended unexpectedly" => ("模型匯入執行緒意外結束", "モデルインポートスレッドが予期せず終了しました", "모델 가져오기 스레드가 예기치 않게 종료되었습니다"),
    "Mouse" => ("滑鼠", "マウス", "마우스"),
    "Mouse Hover" => ("滑鼠懸停", "マウスホバー", "마우스 오버"),
    "Mouse Response" => ("滑鼠回應", "マウスの反応", "마우스 반응"),
    "Movement Mode" => ("移動模式", "移動モード", "이동 모드"),
    "Movement Mode On" => ("移動模式已開啟", "移動モード有効", "이동 모드 켜짐"),
    "New version" => ("發現新版本", "新しいバージョン", "새 버전"),
    "No legacy BongoCat data detected" => ("未偵測到上一代 BongoCat 資料", "以前の BongoCat データは見つかりませんでした", "이전 BongoCat 데이터를 찾지 못했습니다"),
    "No legacy BongoCat data found" => ("找不到上一代 BongoCat 資料", "以前の BongoCat データが見つかりません", "이전 BongoCat 데이터가 없습니다"),
    "Only counts are stored, never input content. When enabled, focused text is read briefly and cleared when switching windows or to password controls." => ("僅儲存字元數量，不儲存輸入內容；開啟後會短暫讀取焦點控制項文字，切換視窗或密碼控制項時清除", "保存されるのは文字数のみで、入力内容は保存されません。有効時はフォーカス中のテキストを一時的に読み取り、ウィンドウやパスワード欄の切り替え時に消去します。", "문자 수만 저장하며 입력 내용은 저장하지 않습니다. 켜면 포커스된 텍스트를 잠시 읽고 창이나 비밀번호 컨트롤을 전환할 때 지웁니다."),
    "Open Settings" => ("開啟設定", "設定を開く", "설정 열기"),
    "Other model-library entries must be imported manually from Settings" => ("其他模型庫項目需在設定頁手動匯入", "その他のモデルライブラリ項目は設定画面から手動でインポートしてください", "다른 모델 라이브러리 항목은 설정 페이지에서 수동으로 가져와야 합니다"),
    "Overall Opacity" => ("整體不透明度", "全体の不透明度", "전체 불투명도"),
    "Percentages are shares of currently available resources. Lower budgets make caches, render resolution, and frame-time targets more conservative." => ("百分比表示允許使用的目前剩餘資源。預算越低，快取、渲染解析度與影格時間目標越保守。", "パーセンテージは現在利用可能なリソースに対する割合です。予算が低いほど、キャッシュ、描画解像度、フレーム時間目標は控えめになります。", "백분율은 현재 사용 가능한 리소스에 대한 비율입니다. 예산이 낮을수록 캐시, 렌더링 해상도, 프레임 시간 목표가 보수적으로 설정됩니다."),
    "Portable Settings" => ("可攜版設定", "ポータブル設定", "포터블 설정"),
    "Quit BongoCat" => ("退出 BongoCat", "BongoCat を終了", "BongoCat 종료"),
    "Raise the dead zone if the paws jitter while the stick is idle; lower it for faster response." => ("若手把靜止時貓爪仍抖動，可適當提高死區；需要更靈敏時則降低。", "スティックが静止しているときに猫の手が震える場合はデッドゾーンを上げ、より敏感にしたい場合は下げてください。", "스틱이 정지해 있을 때 고양이 발이 떨리면 데드존을 높이고, 더 민감하게 하려면 낮추세요."),
    "Random expressions, motions, and audio were not migrated" => ("隨機表情、動作與音訊尚未遷移", "ランダムな表情、モーション、音声は移行されていません", "무작위 표정, 모션, 오디오는 마이그레이션되지 않았습니다"),
    "Reduce opacity while the pointer is over the cat" => ("滑鼠移到貓咪上後降低不透明度", "ポインターが猫の上にある間、不透明度を下げます", "포인터가 고양이 위에 있는 동안 불투명도를 낮춥니다"),
    "Register the current executable as a login item" => ("使用目前程式路徑註冊登入啟動項目", "現在の実行ファイルをログイン項目として登録します", "현재 실행 파일을 로그인 항목으로 등록합니다"),
    "Render Quality" => ("渲染品質", "描画品質", "렌더링 품질"),
    "Rendering Performance" => ("渲染效能", "描画性能", "렌더링 성능"),
    "Resource Budgets" => ("資源預算", "リソース予算", "리소스 예산"),
    "Reverse the model response to horizontal pointer movement" => ("修正模型對滑鼠左右方向的反應", "マウスの左右移動に対するモデルの反応を反転します", "마우스 좌우 이동에 대한 모델 반응을 반전합니다"),
    "Reverse the model response to vertical pointer movement" => ("修正模型對滑鼠上下方向的反應", "マウスの上下移動に対するモデルの反応を反転します", "마우스 상하 이동에 대한 모델 반응을 반전합니다"),
    "Settings" => ("設定", "設定", "설정"),
    "Settings File" => ("設定檔", "設定ファイル", "설정 파일"),
    "Show All Held Keys" => ("顯示所有按下的按鍵", "押しているキーをすべて表示", "눌린 모든 키 표시"),
    "Show Cat" => ("顯示貓咪", "猫を表示", "고양이 표시"),
    "Standard" => ("標準", "標準", "표준"),
    "Standard model" => ("標準模型", "標準モデル", "표준 모델"),
    "Startup & Updates" => ("啟動與更新", "起動とアップデート", "시작 및 업데이트"),
    "Supported Models" => ("支援的模型", "対応モデル", "지원 모델"),
    "Supports .zip / .moc3 / .model3.json / .inp" => ("支援 .zip / .moc3 / .model3.json / .inp", ".zip / .moc3 / .model3.json / .inp に対応", ".zip / .moc3 / .model3.json / .inp 지원"),
    "System" => ("系統", "システム", "시스템"),
    "The previous non-click-through interaction mode was not migrated; movement mode still controls click-through" => ("上一代非穿透互動模式未遷移，新版仍由移動模式控制穿透", "以前の非クリック透過の操作モードは移行されていません。新しいバージョンでは移動モードがクリック透過を制御します", "이전의 비클릭 통과 상호작용 모드는 마이그레이션되지 않았습니다. 새 버전에서는 이동 모드가 클릭 통과를 제어합니다"),
    "This Session" => ("本次執行", "今回の実行", "이번 실행"),
    "Total Input" => ("累計輸入", "累計入力", "누적 입력"),
    "Trigger Delay" => ("觸發延遲", "トリガー遅延", "트리거 지연"),
    "Typing Statistics" => ("打字統計", "タイピング統計", "타이핑 통계"),
    "Update not checked yet" => ("尚未檢查更新", "アップデートはまだ確認していません", "업데이트를 아직 확인하지 않았습니다"),
    "Update-check thread ended unexpectedly" => ("更新檢查執行緒意外結束", "アップデート確認スレッドが予期せず終了しました", "업데이트 확인 스레드가 예기치 않게 종료되었습니다"),
    "Vertical Flip" => ("垂直翻轉", "上下反転", "상하 반전"),
    "Wait Time" => ("等待時間", "待機時間", "대기 시간"),
    "When disabled, each paw shows only the most recently pressed key" => ("關閉時每隻貓爪只顯示最後按下的按鍵", "オフの場合、各猫の手には最後に押したキーだけを表示します", "꺼져 있으면 각 발에는 마지막으로 누른 키만 표시됩니다"),
    "Window & Display" => ("視窗與顯示", "ウィンドウと表示", "창 및 화면"),
    "You are up to date" => ("目前已是最新版本", "最新バージョンです", "최신 버전입니다"),
    "chars" => ("字元", "文字", "자"),
    "current" => ("目前", "現在", "현재"),
    "quality" => ("品質", "品質", "품질"),
    "sec" => ("秒", "秒", "초"),
    "English" => ("英文", "英語", "영어"),
    "Japanese" => ("日文", "日本語", "일본어"),
    "Korean" => ("韓文", "韓国語", "한국어"),
    "Simplified Chinese" => ("簡體中文", "簡体字中国語", "중국어 간체"),
    "Traditional Chinese" => ("繁體中文", "繁体字中国語", "중국어 번체"),
    // Third-party action API
    "Allow" => ("允許", "許可", "허용"),
    "Apps should POST to /v1/authorize and wait for approval in this window; see docs/action-api.md for the full guide." => ("應用程式應向 /v1/authorize 傳送 POST 請求，並在此視窗等待核准；完整說明請見 docs/action-api.md。", "アプリは /v1/authorize に POST し、このウィンドウで承認を待つ必要があります。詳しい手順は docs/action-api.md を参照してください。", "앱은 /v1/authorize에 POST 요청을 보낸 뒤 이 창에서 승인을 기다려야 합니다. 전체 안내는 docs/action-api.md를 참고하세요."),
    "Authorization request denied" => ("已拒絕授權請求", "承認リクエストを拒否しました", "승인 요청을 거부했습니다"),
    "Authorization request is no longer available" => ("授權請求已失效", "承認リクエストは無効になりました", "승인 요청이 더 이상 유효하지 않습니다"),
    "Authorization revoked" => ("授權已撤銷", "承認を取り消しました", "권한이 취소되었습니다"),
    "Authorization saved" => ("授權已儲存", "承認を保存しました", "권한이 저장되었습니다"),
    "Authorized Apps" => ("已授權應用程式", "承認済みアプリ", "승인된 앱"),
    "Could not update authorization. Check the configuration file permissions and try again." => ("無法更新授權。請檢查設定檔權限後再試。", "承認を更新できませんでした。設定ファイルの権限を確認して、もう一度お試しください。", "권한을 업데이트할 수 없습니다. 설정 파일 권한을 확인한 뒤 다시 시도하세요."),
    "Deny" => ("拒絕", "拒否", "거부"),
    "Enable Action API" => ("啟用動作 API", "動作 API を有効にする", "동작 API 사용"),
    "Endpoint" => ("端點位址", "エンドポイント", "엔드포인트"),
    "No third-party apps authorized" => ("尚未授權任何第三方應用程式", "承認済みのサードパーティアプリはありません", "승인된 서드파티 앱이 없습니다"),
    "Only local connections are accepted. Every app must be approved here before it can send actions." => ("僅接受本機連線。每個應用程式都必須先在此處獲得核准，才能傳送動作。", "ローカル接続のみを受け付けます。各アプリはアクションを送信する前に、ここで承認される必要があります。", "로컬 연결만 허용됩니다. 모든 앱은 동작을 보내기 전에 여기에서 승인을 받아야 합니다."),
    "Pending Authorization Request" => ("待授權請求", "承認待ちのリクエスト", "승인 대기 중인 요청"),
    "Revoke" => ("撤銷", "取り消す", "취소"),
    "Service unavailable; the port may already be in use." => ("服務無法使用，連接埠可能已被佔用。", "サービスを利用できません。ポートが既に使用されている可能性があります。", "서비스를 사용할 수 없습니다. 포트가 이미 사용 중일 수 있습니다."),
    "Third-Party Action API" => ("第三方動作 API", "サードパーティ動作 API", "서드파티 동작 API"),
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chinese_locales_use_the_matching_script() {
        assert_eq!(resolve_locale(Some("zh-CN")), Lang::Chinese);
        assert_eq!(resolve_locale(Some("zh_Hans_CN")), Lang::Chinese);
        assert_eq!(resolve_locale(Some("zh-TW")), Lang::ChineseTraditional);
        assert_eq!(resolve_locale(Some("zh_TW")), Lang::ChineseTraditional);
        assert_eq!(resolve_locale(Some("zh-Hant-HK")), Lang::ChineseTraditional);
    }

    #[test]
    fn japanese_korean_and_other_locales_resolve() {
        assert_eq!(resolve_locale(Some("ja-JP")), Lang::Japanese);
        assert_eq!(resolve_locale(Some("ko-KR")), Lang::Korean);
        assert_eq!(resolve_locale(Some("en-US")), Lang::English);
        assert_eq!(resolve_locale(None), Lang::English);
    }

    #[test]
    fn explicit_language_overrides_the_system_locale() {
        assert_eq!(Language::English.resolve(), Lang::English);
        assert_eq!(Language::ChineseSimplified.resolve(), Lang::Chinese);
        assert_eq!(
            Language::ChineseTraditional.resolve(),
            Lang::ChineseTraditional
        );
        assert_eq!(Language::Japanese.resolve(), Lang::Japanese);
        assert_eq!(Language::Korean.resolve(), Lang::Korean);
    }

    #[test]
    fn interface_strings_use_the_selected_translation() {
        assert_eq!(tr(Lang::ChineseTraditional, "键盘", "Keyboard"), "鍵盤");
        assert_eq!(tr(Lang::Japanese, "键盘", "Keyboard"), "キーボード");
        assert_eq!(tr(Lang::Korean, "键盘", "Keyboard"), "키보드");
    }

    #[test]
    fn key_ui_terms_use_natural_localizations() {
        assert_eq!(
            tr(
                Lang::ChineseTraditional,
                "登录时自动启动",
                "Launch at Login"
            ),
            "登入時自動啟動"
        );
        assert_eq!(tr(Lang::ChineseTraditional, "字符", "chars"), "字元");
        assert_eq!(tr(Lang::Japanese, "渲染质量", "Render Quality"), "描画品質");
        assert_eq!(
            tr(Lang::Korean, "渲染质量", "Render Quality"),
            "렌더링 품질"
        );
    }

    #[test]
    fn action_api_terms_use_hand_written_localizations() {
        assert_eq!(
            tr(
                Lang::ChineseTraditional,
                "第三方动作 API",
                "Third-Party Action API"
            ),
            "第三方動作 API"
        );
        assert_eq!(
            tr(
                Lang::Japanese,
                "待授权请求",
                "Pending Authorization Request"
            ),
            "承認待ちのリクエスト"
        );
        assert_eq!(
            tr(
                Lang::Korean,
                "尚未授权第三方应用",
                "No third-party apps authorized"
            ),
            "승인된 서드파티 앱이 없습니다"
        );
    }

    #[test]
    fn dynamic_status_messages_are_localized_for_every_language() {
        assert_eq!(
            detail_message(Lang::Japanese, DetailMessage::ModelImported, "猫"),
            "インポートしました：猫"
        );
        assert_eq!(
            detail_message(Lang::Korean, DetailMessage::UpdateCheckFailed, "timeout"),
            "업데이트 확인 실패: timeout"
        );
        assert_eq!(
            detail_message(
                Lang::ChineseTraditional,
                DetailMessage::CustomModelMigrationFailed,
                "x"
            ),
            "目前的自訂模型未能遷移：x"
        );
    }

    #[test]
    fn all_interface_languages_have_native_and_localized_labels() {
        for language in Language::ALL {
            assert!(!language.key().is_empty());
            assert!(!language.native_label().is_empty());
            assert!(!language.label(Lang::English).is_empty());
        }
        assert_eq!(Language::English.native_label(), "English");
        assert_eq!(Language::English.label(Lang::Chinese), "英文");
        assert_eq!(Language::Auto.label(Lang::English), "Follow System");
        assert_eq!(Language::Auto.label(Lang::Japanese), "システムに従う");
    }
}
