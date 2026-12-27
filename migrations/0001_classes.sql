CREATE TABLE classes (
    class_id SERIAL PRIMARY KEY,
    number INT NOT NULL CHECK (number BETWEEN 1 AND 11),
    letter VARCHAR(1) NOT NULL,
    UNIQUE (number, letter)
);
