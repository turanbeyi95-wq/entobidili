local V = {}
V.__index = V
local function yeni(x, y) return setmetatable({x = x, y = y}, V) end
function V:ekle(d) self.x = self.x + d.x; self.y = self.y + d.y end
function V:uzunlukKare() return self.x * self.x + self.y * self.y end
local konum, hiz = yeni(0, 0), yeni(0.5, 0.25)
local t = 0.0
for i = 0, 2999999 do
  konum:ekle(hiz)
  t = t + konum:uzunlukKare() * 0.000001
end
print(string.format("%.3f", t))
