-- KEYS[1]: The list or zset key (e.g., "bull:myqueue:active")
-- ARGV[1]: "1" if zset, "0" if list
-- ARGV[2]: Start index
-- ARGV[3]: Stop index
-- ARGV[4]: Job key prefix (e.g., "bull:myqueue:")
-- ARGV[5]: Data keyword (pass "" to ignore)
-- ARGV[6]: Failed reason keyword (pass "" to ignore)
-- ARGV[7]: Data keyword negate ("1" = does not include, "0" = includes)
-- ARGV[8]: Failed reason negate ("1" = does not include, "0" = includes)
-- ARGV[9]: Excluded job ID (pass "" to ignore)
-- ARGV[10]: Timestamp filter in Unix ms (pass "" to ignore)
-- ARGV[11]: Timestamp operator ("gte" or "lte")
-- ARGV[12]: Match limit (defaults to 50)

local is_zset = ARGV[1] == "1"
local start_idx = tonumber(ARGV[2])
local stop_idx = tonumber(ARGV[3])
local job_prefix = ARGV[4]

local data_kw = ARGV[5] or ""
local reason_kw = ARGV[6] or ""
local data_negate = ARGV[7] == "1"
local reason_negate = ARGV[8] == "1"
local exclude_job_id = ARGV[9] or ""
local ts_value = tonumber(ARGV[10])
local ts_op = ARGV[11] or "gte"
local match_limit = tonumber(ARGV[12]) or 50
if match_limit < 1 then
    match_limit = 1
end

local need_meta = (ts_value ~= nil) or (reason_kw ~= "")
local need_data = (data_kw ~= "")

local job_ids
if is_zset then
    -- ZREVRANGE is used for delayed, waiting, completed, failed (sorted by timestamp)
    job_ids = redis.call('ZREVRANGE', KEYS[1], start_idx, stop_idx)
else
    -- LRANGE is used for active, wait (standard lists)
    job_ids = redis.call('LRANGE', KEYS[1], start_idx, stop_idx)
end

local matches = {}
local total_scanned = 0

for i, id in ipairs(job_ids) do
    total_scanned = i
    local is_match = true

    -- 1. Excluded Job ID Filter (negated JobId)
    if exclude_job_id ~= "" and id == exclude_job_id then
        is_match = false
    end

    if is_match then
        local job_key = job_prefix .. id

        -- 2. Timestamp & Failed Reason Filters (avoid loading large `data` payloads unless needed)
        if need_meta then
            local meta = redis.call('HMGET', job_key, 'failedReason', 'timestamp')
            local failed_reason = meta[1]
            local timestamp = tonumber(meta[2])

            if is_match and ts_value ~= nil then
                if timestamp == nil then
                    is_match = false
                elseif ts_op == "lte" then
                    if timestamp > ts_value then
                        is_match = false
                    end
                else
                    if timestamp < ts_value then
                        is_match = false
                    end
                end
            end

            -- Plain string match ('1, true' disables Lua pattern/regex matching)
            if is_match and reason_kw ~= "" then
                local found = failed_reason and string.find(failed_reason, reason_kw, 1, true) ~= nil
                if reason_negate then
                    if found then
                        is_match = false
                    end
                else
                    if not found then
                        is_match = false
                    end
                end
            end
        end

        -- 3. Data Keyword Filter (most expensive check, fetched lazily only when needed)
        if is_match and need_data then
            local data = redis.call('HGET', job_key, 'data')
            local found = data and string.find(data, data_kw, 1, true) ~= nil
            if data_negate then
                if found then
                    is_match = false
                end
            else
                if not found then
                    is_match = false
                end
            end
        end
    end

    if is_match then
        table.insert(matches, id)

        if #matches >= match_limit then
            break
        end
    end
end

return {matches, total_scanned}
