local h = {}
for i = 0, 999999 do h[i] = i * 2 end
local t = 0
for i = 0, 999999 do t = t + h[i] end
print(t)
local m = {}
local n = 0
for i = 0, 199999 do
  local k = "k" .. (i % 1000)
  if m[k] == nil then n = n + 1 end
  m[k] = i
end
print(n)
