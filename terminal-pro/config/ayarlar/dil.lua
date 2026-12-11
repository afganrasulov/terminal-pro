-- Arayüz dili: Türkçe (varsayılan) ya da İngilizce. Ayarlar → Görünüm → Dil ile
-- değişir; seçim ~/.wezterm-tercihler.json dosyasında `dil` olarak saklanır.
-- Her yazı kullanıldığı yerde iki dilde yazılır: L('Türkçe', 'English').

local M = {}

local tercih = require('ayarlar.tercihler').oku()
M.kod = tercih.dil == 'en' and 'en' or 'tr'

function M.ingilizce() return M.kod == 'en' end

-- Seçili dildeki yazı.
function M.t(tr, en) return M.kod == 'en' and en or tr end

return M
