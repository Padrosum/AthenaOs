// KatharsisOS Web Tarayıcısı.
// Başlatma: #include "Tarayici.HC"   veya kabuktan   Web("https://...");  /  Web;

#include "/Demo/Tarayici/Sabit.HC"
#include "/Demo/Tarayici/Html.HC"
#include "/Demo/Tarayici/Yerlesim.HC"
#include "/Demo/Tarayici/Form.HC"
#include "/Demo/Tarayici/Arayuz.HC"

// Web("...") önceden tanımladıysa değeri korunur, yoksa NULL'dır.
U8 *TrIlkUrl;

U0 TrCalistir()
{
  WinMax(1);
  tr_cikis = 0;
  tr_kip = TR_KIP_SAYFA;
  tr_once_btn = 0;
  tr_kay_surukle = 0;
  tr_ciz_gerek = 1;
  TrBoyutGuncelle;

  if (TrIlkUrl && TrIlkUrl[0]) {
    U8 *ilk = TrKopyala(TrIlkUrl);
    TrIlkUrl = NULL;
    TrBaslangicYukle(0);
    TrAdresCalistir(ilk);
    Free(ilk);
  } else {
    TrIlkUrl = NULL;
    TrBaslangicYukle(1);
  }

  while (!tr_cikis) {
    // Pencere boyutu ya da tema değiştiyse yeniden yerleştir.
    I64 nw = WinW, nh = WinH;
    if (nw < 160) nw = 160;
    if (nh < 80) nh = 80;
    if (TrRenkSec || nw != tr_win_w || nh != tr_win_h) {
      TrBoyutGuncelle;
      TrYerlestir;
      tr_ciz_gerek = 1;
    }

    I64 k;
    while ((k = KeyScan) != 0) {
      TrTusIsle(k);
      if (tr_cikis) break;
    }
    if (tr_cikis) break;

    TrFareIsle;
    TrAgYokla;

    if (tr_ciz_gerek) {
      TrCiz;
      tr_ciz_gerek = 0;
    } else {
      Sleep(tr_istek_id >= 0 ? 10 : 16);
    }
  }

  TrTumBellekBosalt;
  GrCls;
}

TrCalistir;
