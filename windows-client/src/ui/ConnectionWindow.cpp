#include "ui/ConnectionWindow.h"
#include "App.h"
#include "net/Discovery.h"
#include "security/TrustStore.h"
#include <algorithm>
#include <commctrl.h>
#include <mutex>
#include <thread>

namespace deskpal {
namespace {
constexpr UINT kScanDone = WM_APP + 40;
enum { kPhones=100, kRefresh, kAddress, kConnect, kPair, kAudio, kFullscreen, kFps };
std::wstring Wide(const std::string& s) {
    const int count=MultiByteToWideChar(CP_UTF8,0,s.data(),static_cast<int>(s.size()),nullptr,0);
    std::wstring out(count,0);
    if(count) MultiByteToWideChar(CP_UTF8,0,s.data(),static_cast<int>(s.size()),out.data(),count);
    return out;
}
std::string Utf8(const std::wstring& s) {
    const int count=WideCharToMultiByte(CP_UTF8,0,s.data(),static_cast<int>(s.size()),nullptr,0,nullptr,nullptr);
    std::string out(count,0);
    if(count) WideCharToMultiByte(CP_UTF8,0,s.data(),static_cast<int>(s.size()),out.data(),count,nullptr,nullptr);
    return out;
}
struct PhoneRow { std::wstring title,detail; std::string host,fingerprint; };
class Picker {
public:
    explicit Picker(Options& options):options_(options),audioOn_(options.audioEnabled),fullOn_(options.startFullscreen),fpsChoice_(options.fps==30?1:options.fps==60?2:0) {}
    ~Picker() { if(worker_.joinable())worker_.join(); UnregisterClassW(L"DeskpalConnectionWindow",GetModuleHandleW(nullptr)); for(auto f:fonts_)DeleteObject(f); DeleteObject(background_); }
    bool Run() {
        WNDCLASSW cls{}; cls.lpfnWndProc=Proc; cls.hInstance=GetModuleHandleW(nullptr);
        cls.lpszClassName=L"DeskpalConnectionWindow"; cls.hCursor=LoadCursorW(nullptr,IDC_ARROW);
        cls.hbrBackground=background_; RegisterClassW(&cls);
        const UINT dpi=GetDpiForSystem(); scale_=dpi/96.0;
        fonts_[0]=MakeFont(16,FW_NORMAL); fonts_[1]=MakeFont(30,FW_SEMIBOLD); fonts_[2]=MakeFont(14,FW_NORMAL);
        fonts_[3]=MakeFont(20,FW_SEMIBOLD);fonts_[4]=MakeFont(34,FW_NORMAL);fonts_[5]=MakeFont(13,FW_SEMIBOLD);
        const HWND created=CreateWindowExW(WS_EX_APPWINDOW,cls.lpszClassName,kProductName,
            WS_OVERLAPPED|WS_CAPTION|WS_SYSMENU|WS_MINIMIZEBOX|WS_CLIPCHILDREN, CW_USEDEFAULT,CW_USEDEFAULT,
            S(1040),S(740),nullptr,nullptr,cls.hInstance,this);
        if(!created)return false;
        ShowWindow(hwnd_,SW_SHOWNORMAL); UpdateWindow(hwnd_);
        MSG message{};
        while(IsWindow(hwnd_) && GetMessageW(&message,nullptr,0,0)>0) {
            if(!IsDialogMessageW(hwnd_,&message)){ TranslateMessage(&message); DispatchMessageW(&message); }
        }
        if(worker_.joinable())worker_.join(); // Own callback state until discovery has stopped.
        while(PeekMessageW(&message,nullptr,WM_QUIT,WM_QUIT,PM_REMOVE)){}
        return accepted_;
    }
private:
    int S(int n)const{return static_cast<int>(n*scale_);}
    HFONT MakeFont(int pixels,int weight) {return CreateFontW(-S(pixels),0,0,0,weight,FALSE,FALSE,FALSE,DEFAULT_CHARSET,0,0,CLEARTYPE_QUALITY,0,L"Segoe UI");}
    HWND Control(const wchar_t* cls,const wchar_t* text,int id,int x,int y,int w,int h,DWORD style=0) {
        HWND c=CreateWindowExW(0,cls,text,WS_CHILD|WS_VISIBLE|style,S(x),S(y),S(w),S(h),hwnd_,reinterpret_cast<HMENU>(static_cast<INT_PTR>(id)),nullptr,nullptr);
        SendMessageW(c,WM_SETFONT,reinterpret_cast<WPARAM>(fonts_[0]),TRUE);return c;
    }
    void Label(const wchar_t* text,int x,int y,int w,int h,int font=0) {
        HWND c=Control(L"STATIC",text,0,x,y,w,h);SendMessageW(c,WM_SETFONT,reinterpret_cast<WPARAM>(fonts_[font]),TRUE);
    }
    void Create() {
        Label(L"Hubungkan perangkat",312,32,672,44,1);
        Label(L"Pilih HP Anda. Buka desktop, lalu lanjutkan pekerjaan.",312,86,672,26);
        Label(L"PERANGKAT ANDA",312,142,410,22,5);
        refresh_=Control(L"BUTTON",L"Cari ulang",kRefresh,854,130,130,38,WS_TABSTOP|BS_OWNERDRAW);
        phones_=Control(L"LISTBOX",L"",kPhones,312,180,672,228,WS_TABSTOP|WS_VSCROLL|LBS_NOTIFY|LBS_OWNERDRAWFIXED|LBS_HASSTRINGS|LBS_NOINTEGRALHEIGHT);
        SendMessageW(phones_,LB_SETITEMHEIGHT,0,S(76));
        status_=Control(L"STATIC",L"Mencari HP di jaringan…",0,312,418,672,40);
        SendMessageW(status_,WM_SETFONT,reinterpret_cast<WPARAM>(fonts_[2]),TRUE);
        Label(L"Atau gunakan alamat HP",312,470,672,22,2);
        address_=Control(L"EDIT",L"",kAddress,326,510,644,25,WS_TABSTOP|ES_AUTOHSCROLL);
        SendMessageW(address_,EM_SETLIMITTEXT,253,0);
        SendMessageW(address_,EM_SETCUEBANNER,TRUE,reinterpret_cast<LPARAM>(L"Contoh: 192.168.1.3 · lihat aplikasi di HP"));
        audio_=Control(L"BUTTON",L"Audio laptop",kAudio,312,564,158,38,WS_TABSTOP|BS_OWNERDRAW);
        full_=Control(L"BUTTON",L"Layar penuh",kFullscreen,480,564,158,38,WS_TABSTOP|BS_OWNERDRAW);
        fps_=Control(L"BUTTON",L"FPS otomatis",kFps,648,564,158,38,WS_TABSTOP|BS_OWNERDRAW);
        pair_=Control(L"BUTTON",L"Pairing ulang",kPair,816,564,168,38,WS_TABSTOP|BS_OWNERDRAW);
        Control(L"BUTTON",L"Buka workspace",kConnect,744,634,240,48,WS_TABSTOP|BS_OWNERDRAW);
        Label(L"Koneksi terenkripsi. Cocokkan kode pada kedua layar\nsaat memasangkan HP untuk pertama kali.",312,640,414,42,2);
        LoadSaved(); Scan(); ShowFailure();
    }
    void LoadSaved() {
        security::TrustStore trust;
        trust.Load(); rows_.clear();
        // A shared localhost address does not identify a phone; keep each certificate as a row.
        for(const auto& p:trust.phones())if(!p.lastHost.empty())
            rows_.push_back({Wide(p.name),L"Tersimpan · "+Wide(p.lastHost),p.lastHost,p.fingerprintHex});
        Populate();
    }
    void Populate() {
        SendMessageW(phones_,LB_RESETCONTENT,0,0);
        for(const auto& row:rows_)SendMessageW(phones_,LB_ADDSTRING,0,reinterpret_cast<LPARAM>(row.title.c_str()));
    }
    void Scan() {
        if(scanning_)return;
        if(worker_.joinable())worker_.join();
        scanning_=true;EnableWindow(refresh_,FALSE);SetWindowTextW(status_,L"Mencari HP di jaringan… Alamat manual tetap bisa digunakan.");
        worker_=std::thread([this]{
            std::string error;
            auto found=DiscoverPhones(2500,error);
            {std::lock_guard guard(mutex_);found_=std::move(found);scanError_=std::move(error);}
            PostMessageW(hwnd_,kScanDone,0,0);
        });
    }
    void Scanned() {
        if(worker_.joinable())worker_.join();
        scanning_=false;EnableWindow(refresh_,TRUE);
        LoadSaved();
        std::lock_guard guard(mutex_);
        security::TrustStore trust;trust.Load();
        for(const auto& p:found_) {
            if(p.port!=47800)continue; // Current connection path uses the product's fixed control port.
            const auto* known=trust.FindByPrefix(p.fpPrefix);
            const std::string fp=known?known->fingerprintHex:std::string{};
            auto row=std::find_if(rows_.begin(),rows_.end(),[&](const auto& r){return !fp.empty()&&r.fingerprint==fp;});
            PhoneRow value{Wide(known?known->name:p.name),L"Ditemukan di jaringan · "+Wide(p.host),p.host,fp};
            if(row!=rows_.end())*row=std::move(value);else rows_.push_back(std::move(value));
        }
        Populate();
        SetWindowTextW(status_,found_.empty()?L"Belum menemukan HP. Perangkat tersimpan mungkin belum online;\nAnda juga bisa menggunakan alamat manual.":L"Pilih perangkat untuk melanjutkan. Identitas diperiksa saat koneksi.");
        if(!scanError_.empty())SetWindowTextW(status_,L"Pencarian jaringan belum tersedia. Coba alamat manual atau Cari ulang.");
        ShowFailure();
    }
    void ShowFailure() {
        if(options_.lastConnectionError.empty())return;
        const auto& error=options_.lastConnectionError;
        const bool timeout=error.find("10060")!=std::string::npos || error.find("cannot connect")!=std::string::npos;
        const std::wstring message=timeout?L"HP belum terjangkau. Periksa alamat dan koneksi jaringan,\nlalu coba lagi. Lihat juga kesiapan koneksi pada HP.":Wide(error);
        SetWindowTextW(status_,message.c_str());
    }
    void Connect() {
        wchar_t address[254]{};GetWindowTextW(address_,address,254);
        std::wstring host=address;
        const auto start=host.find_first_not_of(L" \t\r\n");
        host=start==std::wstring::npos?L"":host.substr(start,host.find_last_not_of(L" \t\r\n")-start+1);
        if(host.empty()||host.find_first_of(L" /\\:\t\r\n")!=std::wstring::npos){
            SetWindowTextW(status_,L"Pilih HP atau masukkan alamat IPv4/nama host tanpa port.");SetFocus(address_);return;
        }
        options_.host=Utf8(host);options_.selectedFingerprint.clear();
        options_.quietConnectionErrors=true;options_.lastConnectionError.clear();
        if(selectedHost_==options_.host)options_.selectedFingerprint=selectedIdentity_;
        options_.forcePair=pairOn_;
        options_.audioEnabled=audioOn_;
        options_.startFullscreen=fullOn_;
        options_.fps=fpsChoice_==1?30:fpsChoice_==2?60:0;
        options_.resumeSessionId=0;options_.resumeFingerprint.clear();options_.recoveryWindow=nullptr;
        accepted_=true;DestroyWindow(hwnd_);
    }
    void Draw(const DRAWITEMSTRUCT& d) {
        const bool list=d.CtlID==kPhones;
        const bool primary=d.CtlID==kConnect;
        const bool selected=list?(d.itemState&ODS_SELECTED)!=0:
            d.CtlID==kAudio?audioOn_:d.CtlID==kFullscreen?fullOn_:d.CtlID==kPair?pairOn_:false;
        FillRect(d.hDC,&d.rcItem,background_);
        RECT card=d.rcItem;InflateRect(&card,-S(1),list?-S(5):-S(1));
        const COLORREF fill=primary?RGB(23,91,80):selected?RGB(234,244,236):RGB(255,255,255);
        HBRUSH brush=CreateSolidBrush(fill);HPEN pen=CreatePen(PS_SOLID,S(1),selected?RGB(42,112,87):primary?fill:RGB(222,229,221));
        auto oldBrush=SelectObject(d.hDC,brush);auto oldPen=SelectObject(d.hDC,pen);
        RoundRect(d.hDC,card.left,card.top,card.right,card.bottom,S(16),S(16));
        SelectObject(d.hDC,oldBrush);SelectObject(d.hDC,oldPen);DeleteObject(brush);DeleteObject(pen);
        SetBkMode(d.hDC,TRANSPARENT);SetTextColor(d.hDC,primary?RGB(255,255,255):RGB(26,57,47));
        auto old=SelectObject(d.hDC,fonts_[list?3:0]);RECT rc=card;
        if(!list) {
            std::wstring label;
            if(primary)label=L"Buka workspace  →";
            else if(d.CtlID==kFps)label=fpsChoice_==0?L"FPS otomatis ▾":fpsChoice_==1?L"30 fps ▾":L"60 fps ▾";
            else {wchar_t text[80]{};GetWindowTextW(d.hwndItem,text,80);label=selected?L"✓ "+std::wstring(text):std::wstring(text);}
            DrawTextW(d.hDC,label.c_str(),-1,&rc,DT_CENTER|DT_VCENTER|DT_SINGLELINE);
        } else if(d.itemID<rows_.size()) {
            // Simple native phone silhouette, kept separate from the text and selection ring.
            RECT icon{card.left+S(19),card.top+S(18),card.left+S(39),card.top+S(52)};
            HBRUSH iconBrush=CreateSolidBrush(selected?RGB(210,230,213):RGB(234,239,232));FillRect(d.hDC,&icon,iconBrush);DeleteObject(iconBrush);
            rc.left+=S(59);rc.top+=S(11);rc.right-=S(20);rc.bottom=rc.top+S(25);
            DrawTextW(d.hDC,rows_[d.itemID].title.c_str(),-1,&rc,DT_SINGLELINE|DT_END_ELLIPSIS);
            SelectObject(d.hDC,fonts_[2]);SetTextColor(d.hDC,RGB(83,101,95));rc.top+=S(27);rc.bottom+=S(27);
            DrawTextW(d.hDC,rows_[d.itemID].detail.c_str(),-1,&rc,DT_SINGLELINE|DT_END_ELLIPSIS);
        }
        if(d.itemState&ODS_FOCUS){RECT focus=d.rcItem;InflateRect(&focus,-2,-2);DrawFocusRect(d.hDC,&focus);}
        SelectObject(d.hDC,old);
    }
    void Paint() {
        PAINTSTRUCT paint{};HDC dc=BeginPaint(hwnd_,&paint);
        RECT sidebar{0,0,S(272),S(740)};HBRUSH dark=CreateSolidBrush(RGB(19,53,43));FillRect(dc,&sidebar,dark);DeleteObject(dark);
        SetBkMode(dc,TRANSPARENT);SetTextColor(dc,RGB(238,245,226));
        auto font=SelectObject(dc,fonts_[3]);RECT rc{S(30),S(34),S(245),S(65)};DrawTextW(dc,kProductName,-1,&rc,DT_SINGLELINE);
        SelectObject(dc,fonts_[5]);SetTextColor(dc,RGB(157,189,159));rc={S(30),S(80),S(245),S(102)};DrawTextW(dc,L"ANDROID  /  WINDOWS",-1,&rc,DT_SINGLELINE);
        HPEN line=CreatePen(PS_SOLID,S(2),RGB(142,182,149));auto oldPen=SelectObject(dc,line);auto oldBrush=SelectObject(dc,GetStockObject(HOLLOW_BRUSH));
        RoundRect(dc,S(30),S(221),S(239),S(354),S(14),S(14));MoveToEx(dc,S(130),S(354),nullptr);LineTo(dc,S(130),S(378));MoveToEx(dc,S(99),S(378),nullptr);LineTo(dc,S(161),S(378));
        Rectangle(dc,S(46),S(240),S(142),S(304));Rectangle(dc,S(155),S(240),S(222),S(327));
        SelectObject(dc,oldPen);SelectObject(dc,oldBrush);DeleteObject(line);
        SelectObject(dc,fonts_[4]);SetTextColor(dc,RGB(238,245,226));rc={S(30),S(421),S(250),S(558)};
        DrawTextW(dc,L"Satu HP.\nLebih banyak\nruang.",-1,&rc,DT_WORDBREAK);
        SelectObject(dc,fonts_[2]);SetTextColor(dc,RGB(168,194,169));rc={S(30),S(618),S(242),S(687)};
        DrawTextW(dc,L"Aplikasi dan pekerjaan Anda,\ndi layar yang lebih luas.",-1,&rc,DT_WORDBREAK);
        RECT edit{S(312),S(500),S(984),S(547)};HPEN border=CreatePen(PS_SOLID,S(1),RGB(217,225,216));HBRUSH white=CreateSolidBrush(RGB(255,255,255));
        oldPen=SelectObject(dc,border);oldBrush=SelectObject(dc,white);RoundRect(dc,edit.left,edit.top,edit.right,edit.bottom,S(14),S(14));
        SelectObject(dc,oldPen);SelectObject(dc,oldBrush);DeleteObject(border);DeleteObject(white);SelectObject(dc,font);EndPaint(hwnd_,&paint);
    }
    static LRESULT CALLBACK Proc(HWND hwnd,UINT message,WPARAM wp,LPARAM lp) {
        auto* self=reinterpret_cast<Picker*>(GetWindowLongPtrW(hwnd,GWLP_USERDATA));
        if(message==WM_NCCREATE){self=static_cast<Picker*>(reinterpret_cast<CREATESTRUCTW*>(lp)->lpCreateParams);self->hwnd_=hwnd;SetWindowLongPtrW(hwnd,GWLP_USERDATA,reinterpret_cast<LONG_PTR>(self));}
        if(!self)return DefWindowProcW(hwnd,message,wp,lp);
        switch(message){
        case WM_CREATE:self->Create();return 0;
        case WM_PAINT:self->Paint();return 0;
        case kScanDone:self->Scanned();return 0;
        case WM_COMMAND:
            if(LOWORD(wp)==kRefresh)self->Scan();
            if(LOWORD(wp)==kConnect)self->Connect();
            if(LOWORD(wp)==IDOK)self->Connect();
            if(LOWORD(wp)==kAudio){self->audioOn_=!self->audioOn_;InvalidateRect(self->audio_,nullptr,TRUE);}
            if(LOWORD(wp)==kFullscreen){self->fullOn_=!self->fullOn_;InvalidateRect(self->full_,nullptr,TRUE);}
            if(LOWORD(wp)==kPair){self->pairOn_=!self->pairOn_;InvalidateRect(self->pair_,nullptr,TRUE);}
            if(LOWORD(wp)==kFps){self->fpsChoice_=(self->fpsChoice_+1)%3;InvalidateRect(self->fps_,nullptr,TRUE);}
            if(LOWORD(wp)==IDCANCEL)DestroyWindow(hwnd);
            if(LOWORD(wp)==kPhones&&(HIWORD(wp)==LBN_SELCHANGE||HIWORD(wp)==LBN_DBLCLK)) {
                const auto selected=SendMessageW(self->phones_,LB_GETCURSEL,0,0);
                if(selected!=LB_ERR&&static_cast<size_t>(selected)<self->rows_.size()) {
                    self->selectedHost_=self->rows_[selected].host;self->selectedIdentity_=self->rows_[selected].fingerprint;
                    SetWindowTextW(self->address_,Wide(self->selectedHost_).c_str());
                }
                if(HIWORD(wp)==LBN_DBLCLK)self->Connect();
            }return 0;
        case WM_DRAWITEM:self->Draw(*reinterpret_cast<DRAWITEMSTRUCT*>(lp));return TRUE;
        case WM_CTLCOLORSTATIC:case WM_CTLCOLORBTN:case WM_CTLCOLORLISTBOX:
            SetTextColor(reinterpret_cast<HDC>(wp),RGB(50,70,64));SetBkColor(reinterpret_cast<HDC>(wp),RGB(246,247,243));return reinterpret_cast<LRESULT>(self->background_);
        case WM_CLOSE:DestroyWindow(hwnd);return 0;
        case WM_DESTROY:PostQuitMessage(0);return 0;
        }return DefWindowProcW(hwnd,message,wp,lp);
    }
    Options& options_;double scale_=1;HWND hwnd_=nullptr,phones_=nullptr,refresh_=nullptr,address_=nullptr,status_=nullptr,audio_=nullptr,full_=nullptr,pair_=nullptr,fps_=nullptr;
    HFONT fonts_[6]{};HBRUSH background_=CreateSolidBrush(RGB(246,247,243));
    bool audioOn_=true,fullOn_=false,pairOn_=false;int fpsChoice_=0;
    bool accepted_=false,scanning_=false;std::vector<PhoneRow> rows_;
    std::string selectedHost_,selectedIdentity_;
    std::thread worker_;std::mutex mutex_;std::vector<DiscoveredPhone> found_;std::string scanError_;
};
}
bool ShowConnectionWindow(Options& options){return Picker(options).Run();}
}
