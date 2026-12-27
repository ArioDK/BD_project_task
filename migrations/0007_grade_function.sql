CREATE OR REPLACE FUNCTION calc_grade(
    p_direction VARCHAR,
    t3 INT,
    t4 INT,
    t5 INT,
    p_result INT
) RETURNS INT AS $$
BEGIN
    IF p_direction = 'desc' THEN
        IF p_result <= t5 THEN RETURN 5; END IF;
        IF p_result <= t4 THEN RETURN 4; END IF;
        IF p_result <= t3 THEN RETURN 3; END IF;
        RETURN 2;
    END IF;

    IF p_result >= t5 THEN RETURN 5; END IF;
    IF p_result >= t4 THEN RETURN 4; END IF;
    IF p_result >= t3 THEN RETURN 3; END IF;
    RETURN 2;
END;
$$ LANGUAGE plpgsql IMMUTABLE;
