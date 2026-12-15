-- Kurulum durumu ve profil ayarlari.
-- installed = 0: dosyalar hazir degil, 1: kurulum tamamlandi.

ALTER TABLE instances ADD COLUMN installed INTEGER NOT NULL DEFAULT 0;
