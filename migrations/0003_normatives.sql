CREATE TABLE normatives (
    norm_id SERIAL PRIMARY KEY,
    name VARCHAR(150) NOT NULL UNIQUE,
    unit VARCHAR(50) NOT NULL,
    threshold_3 INT NOT NULL,
    threshold_4 INT NOT NULL,
    threshold_5 INT NOT NULL,
    -- asc: чем выше результат, тем выше оценка; desc: наоборот
    direction VARCHAR(4) NOT NULL CHECK (direction IN ('asc', 'desc'))
);
